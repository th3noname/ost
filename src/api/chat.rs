// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Native Teams chat API (chatsvcagg / chat service)
//!
//! Uses the Skype token with `Authentication: skypetoken={token}` header,
//! bypassing Graph API which requires tenant admin consent for Chat.Read.

use anyhow::{Context, Result};
use serde::Deserialize;

use super::client::TeamsClient;

// -- Response types for the native chat API --

#[derive(Debug, Deserialize)]
struct ConversationsResponse {
    conversations: Option<Vec<Conversation>>,
}

#[derive(Debug, Deserialize)]
struct Conversation {
    id: Option<String>,
    #[serde(rename = "threadProperties")]
    thread_properties: Option<ThreadProperties>,
    #[serde(rename = "lastMessage")]
    last_message: Option<NativeMessage>,
    /// Your own properties for the chat (`alerts`, `consumptionhorizon`…).
    properties: Option<std::collections::HashMap<String, serde_json::Value>>,
}

/// Whether Teams' chat list leaves a chat out (checked against Teams'
/// list on winpc, 2026-11-15). Teams lists chats nothing has been said in
/// yet (group chats and meeting chats alike), but not:
/// - an empty one-on-one chat;
/// - a meeting's lobby chat (`threadSubType` LobbyChat);
/// - a breakout room's chat (a meeting thread with no `meetingChatPolicy`
///   that isn't a backroom);
/// - a meeting's chat you aren't a member of any more (see `left`).
///
/// A town hall's or webinar's "Event group" (a backroom, `backroom`: its
/// `meetingChatType`, which the chat sync tells) has no `meetingChatPolicy`
/// either, and Teams lists it: OST Test 2's "Event group: Quarterly
/// all-hands" (Teams web, 2026-11-29; GitHub #283).
///
/// A group chat you left stays listed: Teams lists "OST TEST 348 invite"
/// and "OST TEST 348 invite B" for ost-test1 and OST Test 2 after both
/// left them (winpc and Teams web, 2026-11-29), unread while someone
/// else's message is the last one.
///
/// Your membership's `interest` doesn't count: someone added to a new chat
/// has none (OST Test 3 in "OST 0.2.0 release", 2026-11-23, even after
/// reading it), and Teams lists the chat for them.
fn unlisted(
    thread: &std::collections::HashMap<String, serde_json::Value>,
    empty: bool,
    one_on_one: bool,
    backroom: bool,
) -> bool {
    let s = |k: &str| thread.get(k).and_then(|v| v.as_str()).unwrap_or_default();
    let meeting = s("threadType") == "meeting";
    (empty && one_on_one)
        || s("threadSubType") == "LobbyChat"
        || (meeting && !backroom && !thread.contains_key("meetingChatPolicy"))
        || (meeting && left(thread))
}

/// The chats you opened or made in this sign-in (TASK-0890): listed even
/// with no last message, as Teams lists a chat it fetched for you (a group
/// chat just made, one opened from search, people, a profile card or a
/// link). A new sign-in starts with none.
fn opened_chats() -> &'static std::sync::Mutex<(u64, std::collections::HashSet<String>)> {
    static OPENED: std::sync::OnceLock<std::sync::Mutex<(u64, std::collections::HashSet<String>)>> =
        std::sync::OnceLock::new();
    OPENED.get_or_init(Default::default)
}

/// Notes that you opened or made chat `id` in this sign-in
/// ([`opened_chats`]).
pub fn note_chat_opened(id: &str) {
    let session = crate::auth::session();
    let mut o = opened_chats().lock().unwrap_or_else(|e| e.into_inner());
    if o.0 != session {
        *o = (session, Default::default());
    }
    o.1.insert(id.to_string());
}

/// Whether you opened or made chat `id` in this sign-in.
fn opened_this_session(id: &str) -> bool {
    let o = opened_chats().lock().unwrap_or_else(|e| e.into_inner());
    o.0 == crate::auth::session() && o.1.contains(id)
}

/// Whether Teams' chat list leaves a chat out for having no last message
/// (Teams 26334.1703's list check: "Item does not have a last message
/// defined or is empty"; TASK-0890). The chat service lists a group chat
/// made for you with `lastMessage: {}` until something is said in it, and a
/// fresh Teams leaves such chats out; Teams desktop lists them because it
/// holds the AddMember it was pushed. So does OST once it knows the chat's
/// newest message (`kept`: quiet_chats, from a push or the CSA delta).
/// Teams' exceptions: your notes chat and "preview-" chats; and, as Teams
/// lists a chat it fetched, one you opened or made in this sign-in
/// (`opened`).
fn no_last_message(id: &str, has_last: bool, kept: bool, opened: bool) -> bool {
    !has_last && !kept && !opened && id != "48:notes" && !id.contains("preview-")
}

/// Whether a one-on-one chat is a bot's (see `ChatInfo::bot`).
fn bot_one_on_one(id: &str, conv: &Conversation) -> bool {
    let Some(pair) = id
        .strip_prefix("19:")
        .and_then(|s| s.strip_suffix("@unq.gbl.spaces"))
    else {
        return false;
    };
    let ends: Vec<String> = pair
        .split('_')
        .map(|g| format!("28:{}", g.to_ascii_lowercase()))
        .collect();
    let from = conv
        .last_message
        .as_ref()
        .and_then(|m| m.from.as_deref())
        .and_then(|f| f.rsplit('/').next())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let added = conv
        .properties
        .as_ref()
        .and_then(|p| p.get("addedBy"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    ends.iter().any(|e| *e == from || *e == added)
}

/// Whether you left the chat (or were only let in for a while, as into a
/// meeting's lobby): Teams' isCurrentUserMember for a chat whose roster it
/// doesn't hold (worker 3398 `sn`): you last left it after you last
/// joined it.
fn left(thread: &std::collections::HashMap<String, serde_json::Value>) -> bool {
    let ms = |k: &str| {
        thread
            .get(k)
            .and_then(|v| {
                v.as_str()
                    .and_then(|s| s.trim().parse::<i64>().ok())
                    .or_else(|| v.as_i64())
            })
            .filter(|t| *t > 0)
    };
    match (ms("lastleaveat"), ms("lastjoinat")) {
        (Some(leave), Some(join)) => join < leave,
        (Some(_), None) => true,
        _ => false,
    }
}

/// Whether a chat is a request you haven't answered (Teams' chat request:
/// someone outside your org, a Teams free user for one, started it and you
/// haven't accepted or blocked it). Teams (shared worker `isInQuarantine`)
/// reads your membership's `relationshipState.inQuarantine` (an object, or
/// the same as a JSON string), else the conversation's `conversationstatus`
/// "AcceptPendingRecipient".
pub fn is_chat_request(conversation: &serde_json::Value) -> bool {
    let state = &conversation["memberProperties"]["relationshipState"];
    let parsed;
    let state = match state.as_str() {
        Some(s) => {
            parsed = serde_json::from_str::<serde_json::Value>(s).unwrap_or_default();
            &parsed
        }
        None => state,
    };
    let quarantined = &state["inQuarantine"];
    if !quarantined.is_null() {
        return quarantined.as_bool().unwrap_or(false)
            || quarantined
                .as_str()
                .is_some_and(|q| q.eq_ignore_ascii_case("true"));
    }
    conversation["properties"]["conversationstatus"].as_str() == Some("AcceptPendingRecipient")
}

/// Whether a chat thread is a one-on-one chat although its id is a
/// thread's (`19:uni01_…@thread.v2`, as every chat with a Teams free user
/// is): its `productThreadType` "OneToOneChat" (a chat they started), or,
/// as Teams' worker decides it, `uniquerosterthread` or `isStickyThread`
/// "true" (a chat a work user started with them is a sticky thread).
pub fn is_one_on_one_thread(thread: &std::collections::HashMap<String, serde_json::Value>) -> bool {
    let s = |k: &str| thread.get(k).and_then(|v| v.as_str()).unwrap_or_default();
    s("productThreadType").eq_ignore_ascii_case("OneToOneChat")
        || s("uniquerosterthread").eq_ignore_ascii_case("true")
        || s("isStickyThread").eq_ignore_ascii_case("true")
}

/// Whether a conversation is one of Teams free's system streams rather
/// than a chat: its call logs (`19:stream01_…@thread.v2`, threadType
/// "streamofcalllogs", streamType "calllogs"; Teams for personal use
/// doesn't list it, seen 2026-11-28).
pub fn is_system_stream(
    id: &str,
    thread: Option<&std::collections::HashMap<String, serde_json::Value>>,
) -> bool {
    let kind = thread
        .and_then(|t| t.get("threadType"))
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    kind.to_ascii_lowercase().starts_with("streamof") || id.starts_with("19:stream01_")
}

/// The one-on-one chats whose ids are a thread's (see
/// `is_one_on_one_thread`), as the chat list last named them.
static ONE_ON_ONE_THREADS: std::sync::RwLock<Option<std::collections::HashSet<String>>> =
    std::sync::RwLock::new(None);

/// Whether the chat list knows `chat_id` as a one-on-one chat with a
/// thread's id (a chat with someone on Teams free).
pub fn known_one_on_one_thread(chat_id: &str) -> bool {
    ONE_ON_ONE_THREADS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|s| s.contains(chat_id))
}

/// What a chat's `alerts` property says of its mute, as Teams reads it
/// (module 141703's tp): "false" muted, "true" not, anything else nothing.
fn alerts_muted(alerts: Option<&str>) -> Option<bool> {
    match alerts.map(|a| a.trim().to_ascii_lowercase()).as_deref() {
        Some("true") => Some(false),
        Some("false") => Some(true),
        _ => None,
    }
}

/// Whether a chat is muted as Teams 26334 has it (module 141703's tN): as
/// its alerts say ([`alerts_muted`], or the sync's isMuted), else, for a
/// meeting chat, by Teams' default in the chat's RSVP mode
/// ([`meeting_chat_muted_in`]).
fn chat_muted(
    alerts: Option<bool>,
    meeting: bool,
    mode: RsvpMode,
    made_by_you: bool,
    rsvp: Option<&str>,
) -> bool {
    alerts.unwrap_or_else(|| meeting && meeting_chat_muted_in(mode, made_by_you, rsvp))
}

// Teams 26334's own values for the RSVP flags (its config-prod chunk,
// config-prod-f36e33779b121485.js, read 2026-12-20): chat's
// enableRSVPBasedMeetingChatNotifications and activityNotification's
// enableMeetingChatNotifications and
// enableRSVPBasedDropdownsForMeetingChatNotificationSettings are [{value:
// true}]. That chunk doesn't set meetingConversation's RSVPv2 flags or its
// threshold, so without ECS they're undefined to Teams: v2 off (p6 then
// gives v1), and the threshold p6's own default, 0.
const RSVP_DEFAULT_V2: bool = false;
const RSVP_DEFAULT_V2_DECLINED: bool = false;
const RSVP_DEFAULT_THRESHOLD_MS: i64 = 0;
const RSVP_DEFAULT_RSVP_BASED: bool = true;
const RSVP_DEFAULT_CHAT_NOTIFICATIONS: bool = true;
const RSVP_DEFAULT_RSVP_DROPDOWNS: bool = true;
const RSVP_DEFAULT_V2_FOLLOW_FALLBACK: bool = false;

/// Teams' RSVP flags for meeting chats, as ECS gives them (OST's own ECS
/// read, the desktop's settings: meetingConversation's
/// enableMeetingChatNotificationRSVPv2, enableMeetingChatNotificationRSVPv2Declined
/// and rsvpV2MessageTimeThreshold; chat's enableRSVPBasedMeetingChatNotifications),
/// else Teams 26334's own values (TASK-0911). What the meeting-chat rules and
/// the Settings page read ([`rsvp_settings`], [`rsvp_mode`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RsvpSettings {
    /// enableMeetingChatNotificationRSVPv2.
    pub v2: bool,
    /// enableMeetingChatNotificationRSVPv2Declined.
    pub v2_declined: bool,
    /// rsvpV2MessageTimeThreshold (ms); None when it isn't a valid time,
    /// which keeps a chat out of the v2 modes, as Teams' p6 does.
    pub v2_threshold_ms: Option<i64>,
    /// enableRSVPBasedMeetingChatNotifications.
    pub rsvp_based: bool,
    /// activityNotification's enableMeetingChatNotifications (the Settings
    /// page's meeting-chat section).
    pub chat_notifications: bool,
    /// activityNotification's
    /// enableRSVPBasedDropdownsForMeetingChatNotificationSettings (Settings'
    /// two v1 dropdowns).
    pub rsvp_dropdowns: bool,
    /// meetingConversation's enableMeetingChatNotificationRSVPv2FollowFallback
    /// (Settings' v2 boxes: Tentative and Follow as one).
    pub v2_follow_fallback: bool,
}

impl RsvpSettings {
    /// Teams 26334's own values, for a flag ECS doesn't set.
    pub const DEFAULT: RsvpSettings = RsvpSettings {
        v2: RSVP_DEFAULT_V2,
        v2_declined: RSVP_DEFAULT_V2_DECLINED,
        v2_threshold_ms: Some(RSVP_DEFAULT_THRESHOLD_MS),
        rsvp_based: RSVP_DEFAULT_RSVP_BASED,
        chat_notifications: RSVP_DEFAULT_CHAT_NOTIFICATIONS,
        rsvp_dropdowns: RSVP_DEFAULT_RSVP_DROPDOWNS,
        v2_follow_fallback: RSVP_DEFAULT_V2_FOLLOW_FALLBACK,
    };
    /// A personal account's (Teams free: Teams' config-life chunk, where
    /// the RSVP-based notifications and dropdowns are off: legacy).
    pub const DEFAULT_PERSONAL: RsvpSettings = RsvpSettings {
        rsvp_based: false,
        rsvp_dropdowns: false,
        ..RsvpSettings::DEFAULT
    };
}

/// Teams' RSVP mode for one meeting chat (module 306743's p6). (v2 for a
/// row made without one, as OST had it before the mode was read.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RsvpMode {
    Legacy,
    V1,
    #[default]
    V2,
    V2Declined,
}

/// Teams' RSVP flags from OST's ECS read, each one ECS doesn't set from
/// [`RsvpSettings::DEFAULT`]. Cheap: no request.
pub fn rsvp_settings() -> RsvpSettings {
    let d = if super::ecs::personal() {
        RsvpSettings::DEFAULT_PERSONAL
    } else {
        RsvpSettings::DEFAULT
    };
    rsvp_settings_from(&|ns, key| super::ecs::setting(ns, key), d)
}

fn rsvp_settings_from(
    get: &dyn Fn(&str, &str) -> Option<serde_json::Value>,
    d: RsvpSettings,
) -> RsvpSettings {
    let flag = |ns: &str, key: &str, default: bool| {
        get(ns, key)
            .and_then(|v| {
                v.as_bool()
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
            })
            .unwrap_or(default)
    };
    // (A threshold Teams can't read as a whole number of ms from 0 to
    // 8.64e15 keeps chats out of v2: p6's isValid.)
    let threshold = match get("meetingConversation", "rsvpV2MessageTimeThreshold") {
        None => d.v2_threshold_ms,
        Some(v) => v
            .as_i64()
            .or_else(|| v.as_f64().filter(|f| f.fract() == 0.0).map(|f| f as i64))
            .filter(|n| (0..=8_640_000_000_000_000).contains(n)),
    };
    RsvpSettings {
        v2: flag(
            "meetingConversation",
            "enableMeetingChatNotificationRSVPv2",
            d.v2,
        ),
        v2_declined: flag(
            "meetingConversation",
            "enableMeetingChatNotificationRSVPv2Declined",
            d.v2_declined,
        ),
        v2_threshold_ms: threshold,
        rsvp_based: flag(
            "chat",
            "enableRSVPBasedMeetingChatNotifications",
            d.rsvp_based,
        ),
        chat_notifications: flag(
            "activityNotification",
            "enableMeetingChatNotifications",
            d.chat_notifications,
        ),
        rsvp_dropdowns: flag(
            "activityNotification",
            "enableRSVPBasedDropdownsForMeetingChatNotificationSettings",
            d.rsvp_dropdowns,
        ),
        v2_follow_fallback: flag(
            "meetingConversation",
            "enableMeetingChatNotificationRSVPv2FollowFallback",
            d.v2_follow_fallback,
        ),
    }
}

impl RsvpMode {
    /// The mode [`RsvpMode::name`] names; v2 (the default) for anything
    /// else, as a row made without one (TASK-0924's re-mute).
    pub fn from_name(name: &str) -> RsvpMode {
        match name {
            "legacy" => RsvpMode::Legacy,
            "v1" => RsvpMode::V1,
            "v2Declined" => RsvpMode::V2Declined,
            _ => RsvpMode::V2,
        }
    }

    /// Teams' name for it ("legacy", "v1", "v2", "v2Declined").
    pub fn name(self) -> &'static str {
        match self {
            RsvpMode::Legacy => "legacy",
            RsvpMode::V1 => "v1",
            RsvpMode::V2 => "v2",
            RsvpMode::V2Declined => "v2Declined",
        }
    }
}

/// [`rsvp_settings`] as JSON for the Settings page, with the mode a chat
/// with a message now would have ("mode").
pub fn rsvp_settings_json() -> serde_json::Value {
    let s = rsvp_settings();
    serde_json::json!({
        "v2": s.v2,
        "v2Declined": s.v2_declined,
        "v2ThresholdMs": s.v2_threshold_ms,
        "rsvpBased": s.rsvp_based,
        "chatNotifications": s.chat_notifications,
        "rsvpDropdowns": s.rsvp_dropdowns,
        "v2FollowFallback": s.v2_follow_fallback,
        "mode": rsvp_mode(&s, Some(crate::clock::now_ms())).name(),
    })
}

/// Teams' RSVP mode for a meeting chat whose last message came at
/// `last_message_ms` (module 306743's p6): v2 (v2Declined with its flag)
/// when v2 is on, the threshold valid and the last message after it; else
/// v1 when RSVP-based notifications are on; else legacy.
pub fn rsvp_mode(s: &RsvpSettings, last_message_ms: Option<i64>) -> RsvpMode {
    match (s.v2, s.v2_threshold_ms, last_message_ms) {
        (true, Some(t), Some(l)) if l > t => {
            if s.v2_declined {
                RsvpMode::V2Declined
            } else {
                RsvpMode::V2
            }
        }
        _ if s.rsvp_based => RsvpMode::V1,
        _ => RsvpMode::Legacy,
    }
}

/// Teams' mute for a meeting chat whose alerts say nothing, in its RSVP
/// mode (module 141703's tD), by your meeting-chat notification settings
/// ([`meeting_chat_settings`], [`MeetingChatSettings::muted`]): never one
/// you made, except in the legacy mode. With Teams' defaults:
/// - v2: muted unless your RSVP is Accepted, Tentative or Follow, and
///   always when Declined;
/// - v2Declined: the same, a Declined RSVP muted only by its own switch
///   (off by default);
/// - v1: Declined and Follow muted, Accepted not, anything else (Tentative,
///   None, none) muted;
/// - legacy: every meeting chat muted, yours too.
///
/// Teams' badge leaves muted chats out (TASK-0911, TASK-0924).
pub fn meeting_chat_muted_in(mode: RsvpMode, made_by_you: bool, rsvp: Option<&str>) -> bool {
    (mode == RsvpMode::Legacy || !made_by_you) && meeting_chat_settings().muted(mode, rsvp)
}

/// [`meeting_chat_muted_in`] in the v2 RSVP mode.
pub fn meeting_chat_muted_by_default(made_by_you: bool, rsvp: Option<&str>) -> bool {
    meeting_chat_muted_in(RsvpMode::V2, made_by_you, rsvp)
}

/// Teams' meeting-chat notification values (module 752862's AP): Settings
/// shows them as Unmute, Mute until I join or send a message, and Mute.
pub const MEETINGS_USER_IS_INVITED_TO: &str = "MeetingsUserIsInvitedTo";
pub const MEETINGS_USER_PARTICIPATES_IN: &str = "MeetingsUserParticipatesIn";
pub const MEETINGS_MANUALLY_UNMUTED: &str = "MeetingsManuallyUnmuted";

/// Your meeting-chat notification settings as Teams 26334 holds them once
/// its preferences merge (module 96102) has read your chatSettings: the
/// values its v1 and legacy RSVP modes read, and the v2 mode's switches
/// (each: that RSVP's meeting chats notify). TASK-0924.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeetingChatSettings {
    /// meetingChatNotification (the legacy mode's one value).
    pub meeting_chat_notification: &'static str,
    /// meetingChatNotificationForAcceptedMeetings.
    pub for_accepted: &'static str,
    /// meetingChatNotificationForTentativeMeetings.
    pub for_tentative: &'static str,
    /// meetingChatNotificationRSVPv2Accepted, …Tentative, …Follow,
    /// …NoResponse and …Declined.
    pub accepted: bool,
    pub tentative: bool,
    pub follow: bool,
    pub no_response: bool,
    pub declined: bool,
}

impl Default for MeetingChatSettings {
    /// Teams' defaults (module 397687's chatSettings defaults).
    fn default() -> Self {
        MeetingChatSettings {
            meeting_chat_notification: MEETINGS_USER_PARTICIPATES_IN,
            for_accepted: MEETINGS_USER_IS_INVITED_TO,
            for_tentative: MEETINGS_USER_PARTICIPATES_IN,
            accepted: true,
            tentative: true,
            follow: true,
            no_response: false,
            declined: false,
        }
    }
}

impl MeetingChatSettings {
    /// Your chatSettings (userPersonalSettings.chatSettings) read as Teams'
    /// merge reads them onto its defaults. A v1 value stands when it's one
    /// of Teams' names (or a call option's); "all", "participated" and
    /// "none" stand for Unmute, Mute until I join and Mute (module 397687's
    /// bA); anything else, an empty string or a non-string leaves the
    /// default. A v2 switch is as saved (JavaScript's truth of any value
    /// but null); else Accepted is whether accepted meetings' value is
    /// Unmute, and Tentative and NoResponse follow the tentative meetings'
    /// value when it's Unmute (on) or Mute (off); else the default.
    pub fn from_chat_settings(chat_settings: &serde_json::Value) -> Self {
        let d = Self::default();
        let v1 = |key: &str, default: &'static str| {
            match chat_settings.get(key).and_then(|v| v.as_str()) {
                Some(MEETINGS_USER_IS_INVITED_TO) | Some("all") => MEETINGS_USER_IS_INVITED_TO,
                Some(MEETINGS_USER_PARTICIPATES_IN) | Some("participated") => {
                    MEETINGS_USER_PARTICIPATES_IN
                }
                Some(MEETINGS_MANUALLY_UNMUTED) | Some("none") => MEETINGS_MANUALLY_UNMUTED,
                // (Module 752862's nM: the chat header's call options.)
                Some("VOICE_CALL") => "VOICE_CALL",
                Some("VIDEO_CALL") => "VIDEO_CALL",
                _ => default,
            }
        };
        let switch = |key: &str| match chat_settings.get(key) {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::Bool(b)) => Some(*b),
            Some(serde_json::Value::Number(n)) => Some(n.as_f64().is_some_and(|n| n != 0.0)),
            Some(serde_json::Value::String(s)) => Some(!s.is_empty()),
            Some(_) => Some(true),
        };
        let for_accepted = v1("meetingChatNotificationForAcceptedMeetings", d.for_accepted);
        let for_tentative = v1(
            "meetingChatNotificationForTentativeMeetings",
            d.for_tentative,
        );
        let from_tentative = match for_tentative {
            MEETINGS_USER_IS_INVITED_TO => Some(true),
            MEETINGS_MANUALLY_UNMUTED => Some(false),
            _ => None,
        };
        MeetingChatSettings {
            meeting_chat_notification: v1("meetingChatNotification", d.meeting_chat_notification),
            for_accepted,
            for_tentative,
            accepted: switch("meetingChatNotificationRSVPv2Accepted")
                .unwrap_or(for_accepted == MEETINGS_USER_IS_INVITED_TO),
            tentative: switch("meetingChatNotificationRSVPv2Tentative")
                .or(from_tentative)
                .unwrap_or(d.tentative),
            follow: switch("meetingChatNotificationRSVPv2Follow").unwrap_or(d.follow),
            no_response: switch("meetingChatNotificationRSVPv2NoResponse")
                .or(from_tentative)
                .unwrap_or(d.no_response),
            declined: switch("meetingChatNotificationRSVPv2Declined").unwrap_or(d.declined),
        }
    }

    /// Teams' mute (module 141703's tD) for a meeting chat whose alerts
    /// say nothing and that you didn't make, in `mode`, by your RSVP
    /// (Teams' tk: anything but Accepted, Declined, Follow or Tentative is
    /// None):
    /// - v2: muted unless that RSVP's switch is on (None: NoResponse's);
    ///   Declined always;
    /// - v2Declined: the same, Declined by its own switch;
    /// - v1: Declined and Follow muted; Accepted unless accepted meetings'
    ///   value is Unmute; anything else unless tentative meetings' is;
    /// - legacy: unless meetingChatNotification is Unmute.
    pub fn muted(&self, mode: RsvpMode, rsvp: Option<&str>) -> bool {
        // (Any other RSVP falls to the arms None takes.)
        let rsvp = rsvp.unwrap_or("None");
        match mode {
            RsvpMode::V2 | RsvpMode::V2Declined => match rsvp {
                "Declined" => mode == RsvpMode::V2 || !self.declined,
                "Accepted" => !self.accepted,
                "Tentative" => !self.tentative,
                "Follow" => !self.follow,
                _ => !self.no_response,
            },
            RsvpMode::V1 => match rsvp {
                "Declined" | "Follow" => true,
                "Accepted" => self.for_accepted != MEETINGS_USER_IS_INVITED_TO,
                _ => self.for_tentative != MEETINGS_USER_IS_INVITED_TO,
            },
            RsvpMode::Legacy => self.meeting_chat_notification != MEETINGS_USER_IS_INVITED_TO,
        }
    }
}

/// Your meeting-chat notification settings, as last handed over (None:
/// Teams' defaults). The desktop hands them over as your settings load or
/// change; the chat list reads them, with no request of its own (the list
/// path reads no user properties: TASK-0849). Each test thread has its
/// own, so one test's settings never reach another's.
#[cfg(not(test))]
static MEETING_CHAT_SETTINGS: std::sync::RwLock<Option<MeetingChatSettings>> =
    std::sync::RwLock::new(None);
#[cfg(test)]
thread_local! {
    static MEETING_CHAT_SETTINGS: std::cell::Cell<Option<MeetingChatSettings>> =
        const { std::cell::Cell::new(None) };
}

/// Your meeting-chat notification settings (Teams' defaults until they're
/// handed over).
pub fn meeting_chat_settings() -> MeetingChatSettings {
    #[cfg(not(test))]
    let s = *MEETING_CHAT_SETTINGS
        .read()
        .unwrap_or_else(|e| e.into_inner());
    #[cfg(test)]
    let s = MEETING_CHAT_SETTINGS.get();
    s.unwrap_or_default()
}

/// Hand over your chatSettings (userPersonalSettings.chatSettings; null
/// for none: Teams' defaults); whether that changed them.
pub fn set_meeting_chat_settings(chat_settings: &serde_json::Value) -> bool {
    let new = MeetingChatSettings::from_chat_settings(chat_settings);
    #[cfg(not(test))]
    let old = MEETING_CHAT_SETTINGS
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .replace(new);
    #[cfg(test)]
    let old = MEETING_CHAT_SETTINGS.replace(Some(new));
    old.unwrap_or_default() != new
}

/// Settings ▸ Notifications and activity ▸ Meetings: the meeting-chat
/// controls Teams 26334's Settings shows for the RSVP flags (settings-app's
/// rR and rM; TASK-0931): the RSVP v2 checkboxes with meeting-chat
/// notifications and v2 on (Declined with its flag; Tentative and Follow
/// one checkbox with the Follow fallback); else the two RSVP dropdowns
/// (accepted, tentative or no response) with rsvpBasedDropdowns; else the
/// one dropdown (meetingChatNotification) with meeting-chat notifications;
/// else none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeetingChatCard {
    None,
    OneDropdown,
    TwoDropdowns,
    Checkboxes {
        declined: bool,
        follow_fallback: bool,
    },
}

/// [`MeetingChatCard`] for these flags.
pub fn meeting_chat_card(s: &RsvpSettings) -> MeetingChatCard {
    if s.chat_notifications && s.v2 {
        MeetingChatCard::Checkboxes {
            declined: s.v2_declined,
            follow_fallback: s.v2_follow_fallback,
        }
    } else if s.rsvp_dropdowns {
        MeetingChatCard::TwoDropdowns
    } else if s.chat_notifications {
        MeetingChatCard::OneDropdown
    } else {
        MeetingChatCard::None
    }
}

/// The Meetings card as JSON for Settings: {layout ("none", "one", "two"
/// or "checkboxes"), declined, followFallback, values}, values being your
/// eight meeting-chat settings as Teams holds them (your chatSettings read
/// through its merge, [`MeetingChatSettings`]): what each control shows,
/// and what Teams saves whole when one changes (TASK-0924's live check: a
/// dropdown's save wrote all eight).
pub fn meeting_chat_card_json(
    card: MeetingChatCard,
    chat_settings: &serde_json::Value,
) -> serde_json::Value {
    let m = MeetingChatSettings::from_chat_settings(chat_settings);
    let (layout, declined, follow_fallback) = match card {
        MeetingChatCard::None => ("none", false, false),
        MeetingChatCard::OneDropdown => ("one", false, false),
        MeetingChatCard::TwoDropdowns => ("two", false, false),
        MeetingChatCard::Checkboxes {
            declined,
            follow_fallback,
        } => ("checkboxes", declined, follow_fallback),
    };
    serde_json::json!({
        "layout": layout,
        "declined": declined,
        "followFallback": follow_fallback,
        "values": {
            "meetingChatNotification": m.meeting_chat_notification,
            "meetingChatNotificationForAcceptedMeetings": m.for_accepted,
            "meetingChatNotificationForTentativeMeetings": m.for_tentative,
            "meetingChatNotificationRSVPv2Accepted": m.accepted,
            "meetingChatNotificationRSVPv2Tentative": m.tentative,
            "meetingChatNotificationRSVPv2Follow": m.follow,
            "meetingChatNotificationRSVPv2NoResponse": m.no_response,
            "meetingChatNotificationRSVPv2Declined": m.declined,
        },
    })
}

/// One of the v1 and legacy modes' values, for those modes' rules:
/// meetingChatNotification, meetingChatNotificationForAcceptedMeetings or
/// meetingChatNotificationForTentativeMeetings, as yours say or by Teams'
/// default; "" for any other key.
pub fn meeting_chat_setting(key: &str) -> &'static str {
    let s = meeting_chat_settings();
    match key {
        "meetingChatNotification" => s.meeting_chat_notification,
        "meetingChatNotificationForAcceptedMeetings" => s.for_accepted,
        "meetingChatNotificationForTentativeMeetings" => s.for_tentative,
        _ => "",
    }
}

/// A meeting chat muted (or not) by your meeting-chat notification
/// settings, its alerts saying nothing: whether you made it and your RSVP,
/// so its mute can follow when your settings change (TASK-0924).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsMute {
    pub made_by_you: bool,
    pub rsvp: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ThreadProperties {
    topic: Option<String>,
    /// Everything else, for the call liveness entries.
    #[serde(flatten)]
    extra: std::collections::HashMap<String, serde_json::Value>,
}

/// A meeting chat's meeting, from its thread's `meeting` property (a JSON
/// string): what the header's Join and Meeting details need.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct ThreadMeeting {
    pub subject: String,
    pub join_url: String,
    pub ical_uid: String,
    pub cancelled: bool,
    pub start: String,
    pub end: String,
    pub organizer_id: String,
    /// `coOrganizerIds` (object ids).
    pub co_organizer_ids: Vec<String>,
    /// `meetingType`: Scheduled, Recurring, Broadcast, …
    pub meeting_type: String,
    /// `tenantId`: the meeting's tenant (Q&A and Whiteboard tabs).
    pub tenant_id: String,
    /// `networkId`: the Viva Engage network of the meeting's Q&A.
    pub network_id: String,
    /// `scenario` ("breakoutRoom" for a room's own chat).
    pub scenario: String,
    /// The `meeting` property's keys (what Teams' meetingInformation can
    /// read), for diagnostics.
    pub keys: Vec<String>,
}

/// The meeting in a thread's properties, if it has one with a join link.
pub fn thread_meeting(properties: &serde_json::Value) -> Option<ThreadMeeting> {
    let raw = properties.get("meeting")?;
    let m: serde_json::Value = match raw {
        serde_json::Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    let s = |k: &str| {
        m.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let meeting = ThreadMeeting {
        subject: s("subject"),
        join_url: s("meetingJoinUrl"),
        ical_uid: s("iCalUid"),
        cancelled: m
            .get("isCancelled")
            .and_then(|c| c.as_bool())
            .unwrap_or(false),
        start: s("startTime"),
        end: s("endTime"),
        organizer_id: s("organizerId"),
        co_organizer_ids: m
            .get("coOrganizerIds")
            .and_then(|c| c.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
        meeting_type: s("meetingType"),
        tenant_id: s("tenantId"),
        network_id: s("networkId"),
        scenario: s("scenario"),
        keys: m
            .as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default(),
    };
    (!meeting.join_url.is_empty()).then_some(meeting)
}

/// A meeting chat's meeting (`GET /v1/threads/{id}`).
pub async fn chat_meeting(client: &TeamsClient, thread: &str) -> Result<Option<ThreadMeeting>> {
    let v = super::thread_read::thread_view(client, thread).await?;
    Ok(v.get("properties").and_then(thread_meeting))
}

/// The call going on in a chat, from its thread's liveness entry
/// (`GET /v1/threads/{id}`): Teams joins it by its id.
pub async fn thread_live_call(client: &TeamsClient, thread: &str) -> Result<Option<LiveCall>> {
    let v = super::thread_read::thread_view(client, thread).await?;
    let properties: std::collections::HashMap<String, serde_json::Value> = v
        .get("properties")
        .and_then(|p| serde_json::from_value(p.clone()).ok())
        .unwrap_or_default();
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Ok(live_call(&properties, now_secs))
}

/// A call going on in a chat, from the thread's liveness entry
/// (`awareness_conversationLiveState:<message id>`, a JSON string), as
/// Teams shows it in the chat list and the chat header.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct LiveCall {
    /// The call's id (`conversationId`).
    pub call_id: String,
    pub conversation_url: String,
    /// `huddleGroupCall` for Meet now.
    pub conversation_type: String,
    pub initiator: String,
    pub initiator_name: String,
    /// The meeting's `meetingData {meetingCode, passcode}`, while a
    /// meeting's call goes on (Teams' active calls keep it and send it
    /// when they join the call where it is).
    pub meeting_data: Option<serde_json::Value>,
}

/// The call going on in a thread, if any: an `Active` liveness entry that
/// hasn't expired (`expiration` is in seconds) at `now_secs`.
pub fn live_call(
    properties: &std::collections::HashMap<String, serde_json::Value>,
    now_secs: u64,
) -> Option<LiveCall> {
    properties
        .iter()
        .filter(|(k, _)| k.starts_with("awareness_conversationLiveState"))
        .filter_map(|(_, v)| serde_json::from_str::<serde_json::Value>(v.as_str()?).ok())
        .find(|v| {
            v.get("status").and_then(|s| s.as_str()) == Some("Active")
                && v.get("expiration")
                    .and_then(|e| e.as_u64())
                    .is_some_and(|e| e > now_secs)
        })
        .map(|v| {
            let s = |k: &str| {
                v.get(k)
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string()
            };
            LiveCall {
                call_id: s("conversationId"),
                conversation_url: s("conversationUrl"),
                conversation_type: s("conversationType"),
                initiator: s("groupCallInitiator"),
                initiator_name: s("groupCallInitiatorDisplayName"),
                meeting_data: v
                    .get("meetingData")
                    .filter(|m| {
                        m.get("meetingCode")
                            .and_then(|c| c.as_str())
                            .is_some_and(|c| !c.is_empty())
                    })
                    .cloned(),
            }
        })
}

#[derive(Debug, Deserialize)]
struct NativeMessage {
    #[serde(rename = "composetime")]
    compose_time: Option<String>,
    #[serde(rename = "originalarrivaltime")]
    original_arrival_time: Option<String>,
    #[serde(rename = "imdisplayname")]
    im_display_name: Option<String>,
    content: Option<String>,
    messagetype: Option<String>,
    /// Who sent it (`…/contacts/8:orgid:…` or `…/contacts/28:…`).
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    properties: Option<serde_json::Value>,
}

/// A chat row's preview of its last message: [`list_preview`], none for an
/// empty text that isn't a system line, cut to 77 bytes and "..." past 80.
/// The flag is `list_preview`'s (shown in italics).
pub fn row_preview(
    content: &str,
    messagetype: &str,
    properties: Option<&serde_json::Value>,
) -> (Option<String>, bool) {
    let (text, system) = list_preview(content, messagetype, properties);
    let preview = Some(text).filter(|t| !t.is_empty() || system).map(|text| {
        if text.len() > 80 {
            let end = text
                .char_indices()
                .map(|(i, _)| i)
                .take_while(|&i| i <= 77)
                .last()
                .unwrap_or(0);
            format!("{}...", &text[..end])
        } else {
            text
        }
    });
    (preview, system)
}

/// A chat's last message as the chat list previews it (Teams' messaging
/// 390776 `u`): system events and media get Teams' own words ("Bot
/// added", "Sent an image", …, flagged `true` so they show in italics);
/// anything else is its text.
pub fn list_preview(
    content: &str,
    messagetype: &str,
    properties: Option<&serde_json::Value>,
) -> (String, bool) {
    use crate::i18n::tr_id;
    let own = |s: String| (s, true);
    if properties.is_some_and(|p| !p["deletetime"].is_null()) {
        return own(tr_id("This message was deleted", "messaging:k6g35f73r"));
    }
    let forwarded = content.is_empty()
        && properties
            .and_then(|p| p.get("forwardTemplateId"))
            .is_some_and(|v| !v.is_null());
    match messagetype {
        "RichText/Media_Card" if content.is_empty() => {
            return own(tr_id("Sent a card", "messaging:k8dmn31tp"));
        }
        "RichText/Media_Card" => return (strip_html(content), false),
        "RichText/Media_CallRecording" | "RichText/Media_CallLocalRecording" => {
            let recording = content.contains("<RecordingContent")
                && content.contains("contentTypes=\"Recording");
            if messagetype == "RichText/Media_CallRecording" && !recording {
                return (String::new(), true);
            }
            return if content.contains("status=\"Initial\"") {
                own(tr_id("Recording has started", "messaging:k7i54d3hc"))
            } else if content.contains("status=\"ChunkFinished\"") {
                own(tr_id("Recording has stopped", "messaging:k2z6nhw6a"))
            } else if content.contains("status=\"Success\"") {
                own(if messagetype == "RichText/Media_CallRecording" {
                    tr_id("Recording is ready", "messaging:k2v2b538c")
                } else {
                    tr_id("Recording has stopped", "messaging:k2z6nhw6a")
                })
            } else {
                (String::new(), true)
            };
        }
        "ThreadActivity/AddMember" => {
            let initiator = between(content, "<initiator>", "</initiator>").unwrap_or_default();
            let targets: Vec<&str> = content
                .split("<target>")
                .skip(1)
                .filter_map(|t| t.split("</target>").next())
                .map(str::trim)
                .filter(|t| *t != initiator.trim())
                .collect();
            if !initiator.is_empty() && targets.is_empty() {
                return own(tr_id("User joined", "messaging:k1rwm6emd"));
            }
            return if targets.iter().any(|t| t.starts_with("28:")) {
                own(tr_id("Bot added", "messaging:kklbpo3c"))
            } else {
                own(tr_id("User added", "messaging:k2vd59ni8"))
            };
        }
        "RichText/Media_CallTranscript" => {
            return own(tr_id("Transcript is available", "messaging:k7gd0qafj"));
        }
        "RichText/Media_Collaborate" => return (String::new(), true),
        // A Loop component with no text.
        "RichText/Media_Embed" if content.is_empty() => {
            return own(tr_id("Loop component", "messaging:kdnv8u7ph"));
        }
        _ => {}
    }
    let trimmed = content.trim();
    if trimmed.starts_with("<img") && trimmed.ends_with('>') && trimmed.matches('<').count() == 1 {
        return own(tr_id("Sent an image", "messaging:k8l5b8qq8"));
    }
    if content.contains("<video") && content.contains("</video>") {
        return own(tr_id("🎥 Video", "messaging:kmpyz4yc"));
    }
    if forwarded {
        return own(tr_id("Forwarded a message", "messaging:k9d6qptd8"));
    }
    (strip_html(content), false)
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    let j = s[i..].find(b)? + i;
    Some(&s[i..j])
}

/// A meeting recording message (`RichText/Media_CallRecording`) in Teams'
/// words (docs/spec/message-types.md §17):
/// - the start and stop rows ("{name} started recording." / "Recording has
///   started", "Recording stopped. Saving recording…");
/// - the result card as "Recording · {title} · {duration} · organizer
///   {name}".
///
/// None for messages Teams doesn't show (no content type).
pub fn recording_summary(content: &str, organizer: Option<&str>) -> Option<String> {
    let attr = |tag: &str, name: &str| -> Option<String> {
        let start = content.find(&format!("<{tag}"))?;
        let rest = &content[start..];
        let end = rest.find('>')?;
        let head = &rest[..end];
        let key = format!("{name}=\"");
        let i = head.find(&key)? + key.len();
        let j = head[i..].find('"')? + i;
        Some(head[i..j].to_string())
    };
    let name_of = |mri: Option<String>| {
        mri.and_then(|m| super::messages::cached_name(&m))
            .filter(|n| !n.is_empty())
    };
    use crate::i18n::{fill, tr_id};
    let status = attr("RecordingStatus", "status").unwrap_or_default();
    if status == "Initial" {
        let auto = attr("RecordingInitiatorId", "isAutoRecording").as_deref() == Some("True");
        return Some(if auto {
            tr_id(
                "Recording started automatically per the organizer's setting.",
                "messaging:k31yglod4",
            )
        } else {
            match name_of(attr("RecordingInitiatorId", "value")) {
                Some(n) => fill(
                    &tr_id("%1 started recording.", "messaging:k200fm25m"),
                    &[&n],
                ),
                None => tr_id("Recording has started", "messaging:k8xknh78u"),
            }
        });
    }
    if status == "ChunkFinished" {
        return Some(match name_of(attr("RecordingTerminatorId", "value")) {
            Some(n) => fill(
                &tr_id(
                    "%1 stopped recording. Saving recording…",
                    "messaging:kc7tejk6o",
                ),
                &[&n],
            ),
            None => tr_id(
                "Recording stopped. Saving recording…",
                "messaging:kdx0yyor8",
            ),
        });
    }
    let title = between(content, "<Title>", "</Title>").map(|t| strip_html(t).trim().to_string());
    let duration = attr("RecordingContent", "duration")
        .map(|d| {
            // "hh:mm:ss[.fff]" as Teams' "#h #m #s" (zero parts left out).
            let parts: Vec<u64> = d
                .split(['.'])
                .next()
                .unwrap_or_default()
                .split(':')
                .filter_map(|p| p.parse().ok())
                .collect();
            let (h, m, s) = match parts.as_slice() {
                [h, m, s] => (*h, *m, *s),
                _ => (0, 0, 0),
            };
            [(h, "h"), (m, "m"), (s, "s")]
                .iter()
                .filter(|(v, _)| *v > 0)
                .map(|(v, u)| format!("{v}{u}"))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|d| !d.is_empty());
    let organizer = organizer
        .map(str::to_string)
        .or_else(|| name_of(attr("MeetingOrganizerId", "value")))
        .filter(|n| !n.is_empty())
        .map(|n| format!("organizer {n}"));
    let parts: Vec<String> = std::iter::once("Recording".to_string())
        .chain(title)
        .chain(duration)
        .chain(organizer)
        .filter(|p| !p.is_empty())
        .collect();
    Some(parts.join(" · "))
}

/// A message as the TUI lists it: the desktop's reading of it, its sender
/// being the name it carries, else your own name (or "You") on yours, else
/// "Unknown"; None when there's nothing to show (deleted, or no text).
fn tui_message(view: super::messages::MessageView, own_name: Option<&str>) -> Option<MessageInfo> {
    let text = view.text.trim();
    if view.deleted || text.is_empty() {
        return None;
    }
    let sender = if !view.sender.trim().is_empty() {
        view.sender.clone()
    } else if view.mine {
        own_name
            .filter(|n| !n.is_empty())
            .unwrap_or("You")
            .to_string()
    } else {
        "Unknown".to_string()
    };
    Some(MessageInfo {
        sender,
        timestamp: view.time.clone(),
        content: text.to_string(),
        subject: view.subject.trim().to_string(),
        // Only messages carry formatting; events and calls are their text.
        html: if view.kind == "message" {
            view.html.clone()
        } else {
            String::new()
        },
        flow: if view.kind == "message" {
            view.flow.clone()
        } else {
            Vec::new()
        },
        files: view.files.iter().map(|f| f.name.clone()).collect(),
    })
}

/// The text of message HTML: tags dropped, script and style elements
/// dropped with their content, entities read (`crate::html_safe::text`,
/// the HTML standard's tokenizer).
///
/// The result is plain text, not HTML: what someone typed as `<img src=..>`
/// arrives as `&lt;img src=..&gt;` and comes out as the literal `<img
/// src=..>` again. Show it only as plain text (QML `textFormat:
/// Text.PlainText`, enforced by desktop/tests/qml_text_format.mjs), or
/// escape it before it goes into rich text (security review H-05).
pub fn strip_html(html: &str) -> String {
    crate::html_safe::text(html)
}

/// Display name for a conversation.
fn conversation_name(conv: &Conversation) -> String {
    if let Some(ref props) = conv.thread_properties
        && let Some(ref topic) = props.topic
        && !topic.is_empty()
    {
        return topic.clone();
    }
    // Fall back to last message sender or the thread ID
    if let Some(ref msg) = conv.last_message
        && let Some(ref name) = msg.im_display_name
        && !name.is_empty()
    {
        return name.clone();
    }
    conv.id.as_deref().unwrap_or("[unknown]").to_string()
}

fn has_topic(conv: &Conversation) -> bool {
    conv.thread_properties
        .as_ref()
        .and_then(|p| p.topic.as_deref())
        .is_some_and(|t| !t.is_empty())
}

/// Someone in a chat, as a group chat's generated name needs them (their
/// short profile).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChatPerson {
    pub mri: String,
    pub display: String,
    pub given: String,
    pub surname: String,
}

/// The longest name list a generated chat name shows before "+N" (Teams'
/// 99234 `p`).
const TITLE_MAX: usize = 26;

/// Text length as JavaScript counts it (UTF-16 units), as Teams measures
/// its chat names.
fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// The name Teams gives a group chat that has none of its own (its chat
/// list and header; worker 98382 `O`/`q` and 99234 `JR`): the people sorted
/// by name, the first three others (not you) by their short names (given
/// names, see `directory::short_name`), as many as fit in 24 characters
/// joined by ", ", or, when they all fit, as a list in the app language
/// (`locale`, Teams' `Intl.ListFormat(locale)`: "A and B", "A, B, and C";
/// "A und B" in de-de) if that is at most 26 long, then ", +N" for the rest
/// (N counting one more than are left out; Teams' ", +" is not
/// translated). "Just me" when you're its
/// only member, "Unknown" when nobody's name is known.
/// `members` are the chat's member MRIs; `people` their known profiles.
pub fn generated_title(
    members: &[String],
    people: &[ChatPerson],
    me: &str,
    locale: &str,
) -> String {
    use crate::i18n::tr_id;
    let unknown = || tr_id("Unknown", "messaging:k7k6gmhup");
    if members.len() == 1 && members[0].eq_ignore_ascii_case(me) {
        return tr_id("Just me", "messaging:kaie41xa2");
    }
    // The profiles in name order (Teams' collator); with three or more, the
    // first three others who have a name, else everyone but you.
    let mut sorted: Vec<&ChatPerson> = people.iter().collect();
    sorted.sort_by(|a, b| {
        a.display
            .to_lowercase()
            .cmp(&b.display.to_lowercase())
            .then_with(|| a.display.cmp(&b.display))
    });
    let shown: Vec<&ChatPerson> = if sorted.len() <= 2 {
        sorted
            .into_iter()
            .filter(|p| !p.mri.eq_ignore_ascii_case(me))
            .collect()
    } else {
        sorted
            .into_iter()
            .filter(|p| !p.mri.eq_ignore_ascii_case(me) && !p.display.is_empty())
            .take(3)
            .collect()
    };
    if shown.is_empty() {
        return unknown();
    }
    let others = members
        .iter()
        .filter(|m| !m.eq_ignore_ascii_case(me))
        .count();
    let names: Vec<String> = shown
        .iter()
        .map(|p| {
            let n = super::directory::short_name(locale, &p.surname, &p.given, &p.display);
            if n.is_empty() { unknown() } else { n }
        })
        .collect();
    // As many names as fit (99234 `S`).
    let mut text = names[0].clone();
    let mut fit = 1;
    while fit < names.len() && js_len(&text) + js_len(&names[fit]) <= TITLE_MAX - 2 {
        text = format!("{text}, {}", names[fit]);
        fit += 1;
    }
    let mut more = (fit < others).then(|| others - fit + 1);
    // All of them: as a list when that fits (99234 `JR`).
    if more.is_none() && fit > 1 {
        let list = crate::i18n::list_and(&names[..fit], locale);
        if js_len(&list) <= TITLE_MAX {
            text = list;
        } else {
            text = names[..fit - 1].join(", ");
            more = Some(2);
        }
    }
    match more {
        Some(n) => format!("{text}, +{n}"),
        None => text,
    }
}

/// Group chats' members by chat (with the roster version they were read
/// at), and people's short profiles by MRI (with when they were read), for
/// the generated chat names.
type MemberCache = std::collections::HashMap<String, (String, Vec<String>)>;
type ProfileCache = std::collections::HashMap<String, (std::time::Instant, ChatPerson)>;
static TITLE_MEMBERS: std::sync::Mutex<Option<MemberCache>> = std::sync::Mutex::new(None);
static TITLE_PROFILES: std::sync::Mutex<Option<ProfileCache>> = std::sync::Mutex::new(None);
/// How long a short profile is used for names before it's read again.
const TITLE_PROFILE_TTL: std::time::Duration = std::time::Duration::from_secs(3600);

/// The generated chat names' members and short profiles, kept on disk
/// between starts (`chat-names.json` in the profile's config folder,
/// owner-only), so a start whose group chats' rosters are unchanged names
/// them without reading their members again (Teams keeps its rosters in
/// its local store too). Members are used while the chat's roster version
/// matches; profiles saved within `KEPT_PROFILES_MAX_AGE` count as read at
/// this start (and are read again after `TITLE_PROFILE_TTL`).
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct KeptNames {
    /// Whose chats these are (your MRI, lowercase): another account's
    /// file is not used.
    me: String,
    /// Chat id → (roster version, member MRIs).
    chats: std::collections::HashMap<String, (String, Vec<String>)>,
    /// Lowercase MRI → (when read, seconds since the epoch, short profile).
    people: std::collections::HashMap<String, (u64, ChatPerson)>,
}

/// How old a kept profile may be and still name a chat at start.
const KEPT_PROFILES_MAX_AGE: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 3600);
/// When each profile loaded from disk was read (seconds since the epoch),
/// until it is read again: saving keeps that time, not the start's.
static KEPT_PROFILE_READ: std::sync::Mutex<Option<std::collections::HashMap<String, u64>>> =
    std::sync::Mutex::new(None);

/// Teams' retention horizon (`threadProperties.retentionHorizonV2`, a
/// number or a numeric string, ms; async-entry `S`: anything else is 0).
fn retention_horizon(v: &serde_json::Value) -> i64 {
    let n = v
        .as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()));
    n.filter(|n| n.is_finite() && *n > 0.0)
        .map_or(0, |n| n as i64)
}

/// A thread or conversation flag as Teams reads it: `true` or "true".
fn truthy_prop(v: &serde_json::Value) -> bool {
    v.as_bool()
        .unwrap_or_else(|| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("true")))
}

/// A meeting chat's `isLiveChatEnabled` read as Teams reads it (module
/// 197978's `_5`): true, 1, or "true", "on" or "1" in any case.
fn live_chat_on(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64() == Some(1.0),
        serde_json::Value::String(s) => {
            matches!(s.to_ascii_lowercase().as_str(), "true" | "on" | "1")
        }
        _ => false,
    }
}

fn kept_names_path() -> Option<std::path::PathBuf> {
    // (Tests name a folder of their own, never the profile's.)
    #[cfg(test)]
    let dir = net_tests::KEPT_NAMES_DIR.with(|d| d.borrow().clone());
    #[cfg(not(test))]
    let dir = {
        // (A start first clears what was set aside too long ago: TASK-0886.)
        crate::auth::kept_aside::at_start();
        crate::config::Config::config_dir().ok()
    };
    dir.map(|d| d.join("chat-names.json"))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

/// Fill the chat names' caches from `path` (once per run, for `me`):
/// members for every kept chat, and profiles that aren't too old.
fn load_kept_names(path: &std::path::Path, me: &str) {
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let Ok(kept) = serde_json::from_slice::<KeptNames>(&bytes) else {
        return;
    };
    if kept.me.is_empty() || !kept.me.eq_ignore_ascii_case(me) {
        return;
    }
    let now = unix_now();
    let at = std::time::Instant::now();
    {
        let mut cache = TITLE_PROFILES.lock().unwrap_or_else(|e| e.into_inner());
        let cache = cache.get_or_insert_with(Default::default);
        let mut read_at = KEPT_PROFILE_READ.lock().unwrap_or_else(|e| e.into_inner());
        let read_at = read_at.get_or_insert_with(Default::default);
        for (mri, (read, p)) in kept.people {
            if now.saturating_sub(read) <= KEPT_PROFILES_MAX_AGE.as_secs()
                && !cache.contains_key(&mri)
            {
                read_at.insert(mri.clone(), read);
                cache.insert(mri, (at, p));
            }
        }
    }
    let mut cache = TITLE_MEMBERS.lock().unwrap_or_else(|e| e.into_inner());
    let cache = cache.get_or_insert_with(Default::default);
    for (id, m) in kept.chats {
        cache.entry(id).or_insert(m);
    }
}

/// Write the chat names' members for `chats` (and their people's
/// profiles) to `path`.
fn save_kept_names(path: &std::path::Path, me: &str, chats: &[(String, String)]) {
    let mut kept = KeptNames {
        me: me.to_ascii_lowercase(),
        ..Default::default()
    };
    {
        let members = TITLE_MEMBERS.lock().unwrap_or_else(|e| e.into_inner());
        for (id, _) in chats {
            if let Some(m) = members.as_ref().and_then(|c| c.get(id)) {
                kept.chats.insert(id.clone(), m.clone());
            }
        }
    }
    let now = unix_now();
    {
        let profiles = TITLE_PROFILES.lock().unwrap_or_else(|e| e.into_inner());
        let read_at = KEPT_PROFILE_READ.lock().unwrap_or_else(|e| e.into_inner());
        for mri in kept.chats.values().flat_map(|(_, m)| m) {
            let mri = mri.to_ascii_lowercase();
            if let Some((at, p)) = profiles.as_ref().and_then(|c| c.get(&mri)) {
                // (A profile from disk keeps its own read time.)
                let read = read_at
                    .as_ref()
                    .and_then(|r| r.get(&mri).copied())
                    .unwrap_or_else(|| now.saturating_sub(at.elapsed().as_secs()));
                kept.people.insert(mri, (read, p.clone()));
            }
        }
    }
    match serde_json::to_vec(&kept) {
        Ok(bytes) => {
            if let Err(e) = crate::private_fs::write_private(path, &bytes) {
                tracing::debug!("chat names not kept: {e}");
            }
        }
        Err(e) => tracing::debug!("chat names not kept: {e}"),
    }
}

/// Members read for a group chat outside the chat list's own reads (the
/// chat opened, its details shown): kept for its name and member line, and
/// saved with the next list read (TASK-0868: named chats' members are read
/// only then).
fn note_title_members(thread: &str, members: &[String]) {
    if members.is_empty()
        || !thread.starts_with("19:")
        || !thread.ends_with("@thread.v2")
        || thread.starts_with("19:meeting_")
    {
        return;
    }
    let roster = ROSTER_VERSIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|r| r.get(thread).cloned())
        .unwrap_or_default();
    TITLE_MEMBERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Default::default)
        .insert(thread.to_string(), (roster, members.to_vec()));
    TITLE_MEMBERS_NOTED.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Untitled group chats' members read at most this many at a time for
/// their names, with `TITLE_READ_GAP` between (8 a second at most).
const TITLE_READS_AT_ONCE: usize = 4;
const TITLE_READ_GAP: std::time::Duration = std::time::Duration::from_millis(500);
/// The longest wait the chat service asks for that the names' reads wait
/// out (as the gate itself does); a longer one leaves them for later.
const TITLE_HOLD_WAITED: std::time::Duration = std::time::Duration::from_secs(2);

/// Group chats whose member read for their name found no members, or
/// was refused (HTTP 4xx other than 429: a chat you left stays listed), by
/// chat: the roster version it was read at and when (TASK-0880). The chat
/// list doesn't read them again while the roster is the same, for
/// `TITLE_MISSING_TTL`.
type MissingMembers = std::collections::HashMap<String, (String, std::time::Instant)>;
static TITLE_MEMBERS_MISSING: std::sync::Mutex<Option<MissingMembers>> =
    std::sync::Mutex::new(None);
const TITLE_MISSING_TTL: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Whether a member read for a chat's name answered for now: it found no
/// members, or the service refused it (not a throttle, a server error or
/// a failed connection, which are asked again at the next list read).
fn members_missing(read: &Result<Vec<String>>) -> bool {
    match read {
        Ok(m) => m.is_empty(),
        Err(e) => e
            .chain()
            .find_map(|c| c.downcast_ref::<super::client::HttpError>())
            .is_some_and(|h| (400..500).contains(&h.status) && h.status != 429),
    }
}

/// The last list read left some untitled chats' members unread (the chat
/// service asked to wait): the next list read names them.
static TITLES_LEFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the last chat list read left untitled chats unnamed for now
/// (the chat service asked to wait): another list read, once it's over,
/// names them.
pub fn chat_names_left() -> bool {
    TITLES_LEFT.load(std::sync::atomic::Ordering::SeqCst)
}

/// Members were noted since the kept names were last saved.
static TITLE_MEMBERS_NOTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Remove the kept chat names (signing out).
pub fn forget_kept_names() {
    if let Some(p) = kept_names_path() {
        let _ = std::fs::remove_file(p);
    }
    // (And the chat list's older slices, kept and in this run: TASK-0908.)
    if let Some(p) = kept_older_path() {
        let _ = std::fs::remove_file(p);
    }
    *OLDER.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Read the short profiles of these people (one request per 50) into the
/// chat names' profile cache, unless read lately.
async fn fetch_title_profiles(client: &TeamsClient, people: &[String]) -> bool {
    let mut wanted: Vec<String> = people
        .iter()
        .filter(|m| m.starts_with("8:"))
        .map(|m| m.to_ascii_lowercase())
        .collect();
    wanted.sort();
    wanted.dedup();
    let missing: Vec<String> = {
        let cache = TITLE_PROFILES.lock().unwrap_or_else(|e| e.into_inner());
        let misses = PROFILE_MISSES.lock().unwrap_or_else(|e| e.into_inner());
        let now = std::time::Instant::now();
        wanted
            .iter()
            .filter(|m| {
                cache
                    .as_ref()
                    .and_then(|c| c.get(*m))
                    .is_none_or(|(at, _)| at.elapsed() > TITLE_PROFILE_TTL)
            })
            .filter(|m| !misses.fresh(m, now))
            .cloned()
            .collect()
    };
    let mut fetched = false;
    for chunk in missing.chunks(50) {
        // (Once more after a moment: right after start the middle tier's
        // token can still be on its way.)
        let read = match super::directory::short_profile_records(client, chunk).await {
            Ok(r) => Ok(r),
            Err(_) => {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                super::directory::short_profile_records(client, chunk).await
            }
        };
        match read {
            Ok(records) => {
                fetched |= !records.is_empty();
                let mut cache = TITLE_PROFILES.lock().unwrap_or_else(|e| e.into_inner());
                let cache = cache.get_or_insert_with(Default::default);
                for r in records {
                    let s = |k: &str| {
                        r.get(k)
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string()
                    };
                    let mri = s("mri").to_ascii_lowercase();
                    if mri.is_empty() {
                        continue;
                    }
                    let person = ChatPerson {
                        mri: mri.clone(),
                        display: s("displayName"),
                        given: s("givenName"),
                        surname: s("surname"),
                    };
                    if let Some(r) = KEPT_PROFILE_READ
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .as_mut()
                    {
                        r.remove(&mri);
                    }
                    cache.insert(mri, (std::time::Instant::now(), person));
                }
                // (People it doesn't know, such as deleted accounts, aren't
                // asked for again on every reload.)
                let now = std::time::Instant::now();
                let mut misses = PROFILE_MISSES.lock().unwrap_or_else(|e| e.into_inner());
                for m in chunk {
                    if cache
                        .get(m)
                        .is_none_or(|(at, _)| at.elapsed() > TITLE_PROFILE_TTL)
                    {
                        misses.note(m, now + NAME_MISS_TTL);
                    }
                }
            }
            Err(e) => {
                tracing::debug!("short profiles for chat names: {e:#}");
                let now = std::time::Instant::now();
                let mut misses = PROFILE_MISSES.lock().unwrap_or_else(|e| e.into_inner());
                for m in chunk {
                    misses.note(m, now + NAME_ERROR_TTL);
                }
            }
        }
    }
    fetched
}

/// Lookups that found no name, by lowercase MRI, with when to try again,
/// so a chat-list reload or a message page doesn't ask for a deleted
/// account (or ask again right after a failed request) every time.
#[derive(Default)]
struct NameMisses(std::collections::HashMap<String, std::time::Instant>);

impl NameMisses {
    /// Whether `mri` failed lately (not to be asked for until later).
    fn fresh(&self, mri: &str, now: std::time::Instant) -> bool {
        self.0
            .get(&mri.to_ascii_lowercase())
            .is_some_and(|until| *until > now)
    }

    /// Remember that `mri` found no name, until `until`.
    fn note(&mut self, mri: &str, until: std::time::Instant) {
        // (Expired entries go once the map grows.)
        if self.0.len() >= 4096 {
            let now = std::time::Instant::now();
            self.0.retain(|_, u| *u > now);
        }
        self.0.insert(mri.to_ascii_lowercase(), until);
    }

    /// Forget `mri` (its name was found).
    fn clear(&mut self, mri: &str) {
        self.0.remove(&mri.to_ascii_lowercase());
    }
}

/// People the short profiles didn't know (or couldn't be read for) lately.
static PROFILE_MISSES: std::sync::LazyLock<std::sync::Mutex<NameMisses>> =
    std::sync::LazyLock::new(Default::default);
/// People no lookup found a name for lately (Graph didn't know them either).
static NAME_MISSES: std::sync::LazyLock<std::sync::Mutex<NameMisses>> =
    std::sync::LazyLock::new(Default::default);
/// How long a person no lookup knows isn't asked for again.
const NAME_MISS_TTL: std::time::Duration = std::time::Duration::from_secs(600);
/// How long after a failed request (throttled, offline) the people in it
/// aren't asked for again.
const NAME_ERROR_TTL: std::time::Duration = std::time::Duration::from_secs(60);

/// A person's name if already known: from the chat names' profiles, else
/// from the names learnt from messages and lookups.
fn cached_person_name(mri: &str) -> Option<String> {
    known_person_name(mri)
        .or_else(|| super::messages::cached_name(mri))
        .or_else(|| super::messages::cached_name(&mri.to_ascii_lowercase()))
        .filter(|n| !n.trim().is_empty())
}

/// People's display names by lowercase MRI, as quickly as they can be
/// had: the short profiles read lately (read again, one request per 50,
/// once an hour), the names learnt from messages, then Graph for the work
/// users still unnamed (one `$batch` per 20, a few at once). People no
/// lookup finds aren't asked for again for a while.
pub(crate) async fn people_names(
    client: &TeamsClient,
    mris: &[String],
) -> std::collections::HashMap<String, String> {
    let wanted = names_wanted(mris, std::time::Instant::now());
    fetch_title_profiles(client, &wanted).await;
    let (mut out, unnamed) = split_known(wanted);
    let ask: Vec<(String, String)> = unnamed
        .iter()
        .filter_map(|m| {
            let oid = crate::identity::work_object_id(m)?;
            uuid::Uuid::parse_str(oid).ok()?;
            Some((m.clone(), oid.to_string()))
        })
        .collect();
    let found = graph_display_names(client, &ask).await;
    out.extend(settle_names(unnamed, &found, std::time::Instant::now()));
    out
}

/// The people to name (lowercase person MRIs, each once), less those no
/// lookup found lately and whose name isn't known otherwise.
fn names_wanted(mris: &[String], now: std::time::Instant) -> Vec<String> {
    let mut wanted: Vec<String> = mris
        .iter()
        .filter(|m| m.starts_with("8:"))
        .map(|m| m.to_ascii_lowercase())
        .collect();
    wanted.sort();
    wanted.dedup();
    let misses = NAME_MISSES.lock().unwrap_or_else(|e| e.into_inner());
    wanted.retain(|m| !misses.fresh(m, now) || cached_person_name(m).is_some());
    wanted
}

/// The names known already, and the people still unnamed.
fn split_known(wanted: Vec<String>) -> (std::collections::HashMap<String, String>, Vec<String>) {
    let mut known = std::collections::HashMap::new();
    let mut unnamed = Vec::new();
    for m in wanted {
        match cached_person_name(&m) {
            Some(n) => {
                known.insert(m, n);
            }
            None => unnamed.push(m),
        }
    }
    (known, unnamed)
}

/// Take Graph's answers for the people still unnamed: the names found are
/// remembered (and returned); the rest are misses, asked for again after
/// NAME_ERROR_TTL when the request failed, else after NAME_MISS_TTL.
fn settle_names(
    unnamed: Vec<String>,
    found: &std::collections::HashMap<String, std::result::Result<String, bool>>,
    now: std::time::Instant,
) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let mut misses = NAME_MISSES.lock().unwrap_or_else(|e| e.into_inner());
    for m in unnamed {
        match found.get(&m) {
            Some(Ok(n)) => {
                misses.clear(&m);
                super::messages::remember_name(&m, n);
                out.insert(m, n.clone());
            }
            Some(Err(true)) => misses.note(&m, now + NAME_ERROR_TTL),
            _ => misses.note(&m, now + NAME_MISS_TTL),
        }
    }
    out
}

/// Work users' display names from Graph (`GET /users/{oid}` in one
/// `$batch` per 20, up to four batches at once), by the MRI they were
/// asked for: Err(true) where the request failed (throttled, offline) and
/// may work shortly, Err(false) where Graph has no such user.
async fn graph_display_names(
    client: &TeamsClient,
    people: &[(String, String)],
) -> std::collections::HashMap<String, std::result::Result<String, bool>> {
    let chunks: Vec<&[(String, String)]> = people.chunks(20).collect();
    let mut out = std::collections::HashMap::new();
    for group in chunks.chunks(4) {
        let replies = futures::future::join_all(group.iter().map(|c| graph_batch(client, c))).await;
        for (chunk, reply) in group.iter().zip(replies) {
            out.extend(batch_names(chunk, reply.as_ref()));
        }
    }
    out
}

/// One Graph `$batch` of `GET /users/{oid}?$select=displayName` for these
/// people ((MRI, oid)), asked with the ids "0", "1", …; None if it failed.
async fn graph_batch(
    client: &TeamsClient,
    chunk: &[(String, String)],
) -> Option<serde_json::Value> {
    let body = serde_json::json!({ "requests": chunk.iter().enumerate().map(|(i, (_, oid))| serde_json::json!({
        "id": i.to_string(),
        "method": "GET",
        "url": format!("/users/{oid}?$select=displayName"),
    })).collect::<Vec<_>>() });
    match client.graph_post("/$batch", &body).await {
        Ok(r) => r.json().await.ok(),
        Err(e) => {
            tracing::debug!("people's names from Graph: {e:#}");
            None
        }
    }
}

/// One Graph `$batch` reply's names for `chunk` ((MRI, oid), asked with
/// the ids "0", "1", …): the name, Err(false) where Graph has no such user,
/// Err(true) where that request (or the whole batch, `reply` None) failed.
fn batch_names(
    chunk: &[(String, String)],
    reply: Option<&serde_json::Value>,
) -> Vec<(String, std::result::Result<String, bool>)> {
    let mut out: Vec<(String, std::result::Result<String, bool>)> =
        chunk.iter().map(|(m, _)| (m.clone(), Err(true))).collect();
    for r in reply
        .and_then(|v| v["responses"].as_array())
        .into_iter()
        .flatten()
    {
        let Some(i) = r["id"].as_str().and_then(|i| i.parse::<usize>().ok()) else {
            continue;
        };
        let Some(slot) = out.get_mut(i) else {
            continue;
        };
        slot.1 = match r["status"].as_u64() {
            Some(200) => r["body"]["displayName"]
                .as_str()
                .filter(|n| !n.trim().is_empty())
                .map(str::to_string)
                .ok_or(false),
            Some(400 | 403 | 404) => Err(false),
            _ => Err(true),
        };
    }
    out
}

/// The names made from members for the group chats `read` (id, roster
/// version: the untitled ones, named after their members) and `known` (the
/// named ones, whose member line go-to shows under their topic). An
/// untitled chat's members are read when they aren't kept for its roster
/// version; a named chat's never are: they come from what was kept (a read
/// when the chat was opened, TASK-0868), so a first sign-in doesn't read
/// every group chat's thread at once. Chats whose members aren't known are
/// left out.
async fn generated_titles(
    client: &TeamsClient,
    read: &[(String, String)],
    known: &[(String, String)],
    me: &str,
) -> std::collections::HashMap<String, String> {
    let kept = kept_names_path();
    // (What this read is saved only if the account is still signed in.)
    let session = crate::auth::session();
    static KEPT_LOADED: std::sync::Once = std::sync::Once::new();
    if let Some(path) = &kept {
        KEPT_LOADED.call_once(|| load_kept_names(path, me));
    }
    let mut members: std::collections::HashMap<String, Vec<String>> = Default::default();
    let mut need: Vec<(String, String)> = Vec::new();
    {
        let cache = TITLE_MEMBERS.lock().unwrap_or_else(|e| e.into_inner());
        let missing = TITLE_MEMBERS_MISSING
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        for (id, roster) in read {
            match cache
                .as_ref()
                .and_then(|c| c.get(id))
                .filter(|(r, _)| r == roster)
            {
                Some((_, m)) => {
                    members.insert(id.clone(), m.clone());
                }
                // (Read lately and found none: not again yet.)
                None if missing
                    .as_ref()
                    .and_then(|m| m.get(id))
                    .is_some_and(|(r, at)| r == roster && at.elapsed() < TITLE_MISSING_TTL) => {}
                None => need.push((id.clone(), roster.clone())),
            }
        }
        // (Named chats: whatever was kept, whichever roster it was read for.)
        for (id, _) in known {
            if let Some((_, m)) = cache.as_ref().and_then(|c| c.get(id)) {
                members.insert(id.clone(), m.clone());
            }
        }
    }
    let chats: Vec<(String, String)> = [read, known].concat();
    let chats = chats.as_slice();
    // A few at a time, in the list's order (the rows shown first), paced
    // (TASK-0868: a first sign-in read 115 threads within a minute, and the
    // chat service held every call for over two minutes). A short wait the
    // service asks for is waited out and the throttled reads asked again
    // once; while a longer one runs, the rest are left for a later list
    // read (TITLES_LEFT).
    let read_members = !need.is_empty();
    let gate = client.chat_service_url();
    let mut queue: std::collections::VecDeque<(String, String)> = need.into_iter().collect();
    let mut asked_again: std::collections::HashSet<String> = Default::default();
    let mut left = 0;
    let mut first = true;
    while !queue.is_empty() {
        if !first {
            tokio::time::sleep(TITLE_READ_GAP).await;
        }
        first = false;
        let hold = super::client::chat_gate::remaining(&gate);
        if hold > TITLE_HOLD_WAITED {
            left += queue.len();
            break;
        }
        client.wait_for_chat_gate().await;
        let chunk: Vec<(String, String)> = queue
            .drain(..queue.len().min(TITLE_READS_AT_ONCE))
            .collect();
        let read =
            futures::future::join_all(chunk.iter().map(|(id, _)| thread_member_ids(client, id)))
                .await;
        let mut cache = TITLE_MEMBERS.lock().unwrap_or_else(|e| e.into_inner());
        let cache = cache.get_or_insert_with(Default::default);
        let mut missing = TITLE_MEMBERS_MISSING
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let missing = missing.get_or_insert_with(Default::default);
        for ((id, roster), m) in chunk.into_iter().zip(read) {
            if members_missing(&m) {
                missing.insert(id.clone(), (roster.clone(), std::time::Instant::now()));
            } else if m.is_ok() {
                missing.remove(&id);
            }
            match m {
                Ok(m) if !m.is_empty() => {
                    cache.insert(id.clone(), (roster, m.clone()));
                    members.insert(id, m);
                }
                Ok(_) => {}
                Err(e) if super::client::is_throttled(&e) => {
                    if asked_again.insert(id.clone()) {
                        queue.push_front((id, roster));
                    } else {
                        left += 1;
                    }
                }
                Err(e) => tracing::debug!("chat members for its name: {e:#}"),
            }
        }
    }
    if left > 0 {
        tracing::info!(
            left,
            "chat names left for a later list read (the chat service asked to wait)"
        );
    }
    TITLES_LEFT.store(left > 0, std::sync::atomic::Ordering::SeqCst);
    // Their short profiles (one request per 50 people not known lately).
    let wanted: Vec<String> = members.values().flatten().cloned().collect();
    let read_profiles = fetch_title_profiles(client, &wanted).await;
    let noted = TITLE_MEMBERS_NOTED.swap(false, std::sync::atomic::Ordering::SeqCst);
    if (read_members || read_profiles || noted)
        && let Some(path) = &kept
    {
        crate::auth::save_in_session(session, || save_kept_names(path, me, chats));
    }
    let locale = crate::i18n::locale();
    let cache = TITLE_PROFILES.lock().unwrap_or_else(|e| e.into_inner());
    members
        .into_iter()
        .map(|(id, m)| {
            let people: Vec<ChatPerson> = m
                .iter()
                .filter_map(|mri| {
                    cache
                        .as_ref()
                        .and_then(|c| c.get(&mri.to_ascii_lowercase()))
                        .map(|(_, p)| p.clone())
                })
                .collect();
            let title = generated_title(&m, &people, me, &locale);
            (id, title)
        })
        .collect()
}

/// A consumption horizon's arrival time ("<arrival>;<client time>;<id>",
/// Teams' `OV`: 0 unless all three parts are there).
pub fn horizon_arrival(h: &str) -> i64 {
    let parts: Vec<&str> = h.split(';').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty()) {
        return 0;
    }
    match (parts[0].parse::<i64>(), parts[1].parse::<f64>()) {
        (Ok(a), Ok(_)) => a,
        _ => 0,
    }
}

/// A chat's roster title (Teams' `chatTitle.longTitle`): every member's
/// full name, you included, in name order, as last read for its names
/// (members whose profile isn't known are left out). Teams' go-to matches
/// group and meeting chats on it (gotoEnableRosterMatchForNamedGroups).
fn title_member_names(members: &[String]) -> Vec<String> {
    let cache = TITLE_PROFILES.lock().unwrap_or_else(|e| e.into_inner());
    let mut names: Vec<String> = members
        .iter()
        .filter_map(|m| {
            cache
                .as_ref()
                .and_then(|c| c.get(&m.to_ascii_lowercase()))
                .map(|(_, p)| p.display.clone())
        })
        .filter(|n| !n.is_empty())
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// Teams' `maxMembersForMeetingForTitleCaching` (live default 50): a
/// meeting chat with more members gets no roster title.
fn meeting_title_members_max() -> usize {
    super::ecs::setting("sync", "maxMembersForMeetingForTitleCaching")
        .and_then(|v| v.as_u64())
        .map_or(50, |n| n as usize)
}

/// A chat's members as they were last read for its generated name.
/// The last message's sender name (`imdisplayname`) when someone other
/// than `me` sent it (its `from` is a contact link ending in their MRI).
fn sender_name_unless(conv: &serde_json::Value, me: &str) -> Option<String> {
    let from = conv["lastMessage"]["from"].as_str()?.to_ascii_lowercase();
    (!me.is_empty() && !from.ends_with(&me.to_ascii_lowercase()))
        .then(|| conv["lastMessage"]["imdisplayname"].as_str())
        .flatten()
        .filter(|n| !n.trim().is_empty())
        .map(str::to_string)
}

/// The last message's sender name when `mri` sent it.
fn sender_name_if(conv: &serde_json::Value, mri: &str) -> Option<String> {
    let from = conv["lastMessage"]["from"].as_str()?.to_ascii_lowercase();
    from.ends_with(&mri.to_ascii_lowercase())
        .then(|| conv["lastMessage"]["imdisplayname"].as_str())
        .flatten()
        .filter(|n| !n.trim().is_empty())
        .map(str::to_string)
}

/// A person's name from the chat names' profiles, if read lately.
fn known_person_name(mri: &str) -> Option<String> {
    TITLE_PROFILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|c| c.get(&mri.to_ascii_lowercase()))
        .map(|(_, p)| p.display.clone())
        .filter(|n| !n.is_empty())
}

fn known_title_members(id: &str) -> Vec<String> {
    TITLE_MEMBERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|c| c.get(id))
        .map(|(_, m)| m.clone())
        .unwrap_or_default()
}

/// The other participant of a 1:1 chat, from its id
/// `19:<oid>_<oid>@unq.gbl.spaces`. None if the id is not that shape or
/// does not include `me`.
pub(crate) fn other_member_oid(chat_id: &str, me: &str) -> Option<String> {
    let inner = chat_id
        .strip_prefix("19:")?
        .strip_suffix("@unq.gbl.spaces")?;
    let (a, b) = inner.split_once('_')?;
    let valid = |s: &str| s.len() == 36 && s.chars().all(|c| c == '-' || c.is_ascii_hexdigit());
    if !valid(a) || !valid(b) {
        return None;
    }
    if a.eq_ignore_ascii_case(me) {
        Some(b.to_string())
    } else if b.eq_ignore_ascii_case(me) {
        Some(a.to_string())
    } else {
        None
    }
}

/// A user's display name (by object id or `8:orgid:` MRI): known, else
/// their short profile, else Graph.
pub async fn user_display_name(client: &TeamsClient, user: &str) -> Option<String> {
    let oid = crate::identity::work_object_id(user).unwrap_or(user);
    let mri = format!("8:orgid:{}", oid.to_ascii_lowercase());
    people_names(client, std::slice::from_ref(&mri))
        .await
        .remove(&mri)
}

/// How long `teams-cli chats` waits in all for the group names a chat
/// service hold left (TASK-1031).
const PRINTED_NAMES_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// The chat list for printing once: the group names a chat-service hold
/// left are read again after it ends (the rest of the hold plus 1 s), at
/// most twice and within `budget` in all; a longer hold isn't waited for.
/// True when names are still left. (The desktop and the TUI read the list
/// again on their own timers.)
async fn chats_to_print(
    client: &TeamsClient,
    limit: usize,
    budget: std::time::Duration,
) -> Result<(Vec<ChatInfo>, bool)> {
    let mut chats = list_chats_data(client, limit).await?;
    let mut left = budget;
    for _ in 0..2 {
        if !chat_names_left() {
            break;
        }
        let hold = super::client::chat_gate::remaining(&client.chat_service_url());
        let wait = hold + std::time::Duration::from_secs(1);
        if wait > left {
            break;
        }
        left -= wait;
        tokio::time::sleep(wait).await;
        // (A failed read keeps the list already read: its names are still
        // left, and the stderr line says so.)
        match list_chats_data(client, limit).await {
            Ok(c) => chats = c,
            Err(e) => {
                tracing::debug!("chat list not read again for the names left: {e:#}");
                break;
            }
        }
    }
    Ok((chats, chat_names_left()))
}

/// List recent chats using the native Teams API (prints to stdout).
pub async fn list_chats(limit: usize) -> Result<()> {
    let client = TeamsClient::new().await?;
    let (chats, names_left) = chats_to_print(&client, limit, PRINTED_NAMES_WAIT).await?;
    if names_left {
        eprintln!("Teams asked OST to slow down: some group chat names couldn't be read.");
    }

    println!("\nRecent Chats:");
    println!("{:-<60}", "");

    if chats.is_empty() {
        println!("  (no chats found)");
        return Ok(());
    }

    for chat in &chats {
        println!("{}", chat.name);
        println!("  ID: {}", chat.id);

        if let Some(ref time) = chat.last_message_time {
            println!("  Last: {}", time);
        }
        if let Some(ref preview) = chat.last_message_preview
            && !preview.trim().is_empty()
        {
            let sender = chat.last_message_sender.as_deref().unwrap_or("?");
            println!("  [{}]: {}", sender, preview.trim());
        }

        println!();
    }

    Ok(())
}

/// Read messages from a specific chat thread (prints to stdout).
pub async fn read_messages(chat_id: &str, limit: usize) -> Result<()> {
    let client = TeamsClient::new().await?;
    let msgs = read_messages_data(&client, chat_id, limit).await?;

    if msgs.is_empty() {
        println!("(no messages)");
        return Ok(());
    }

    for msg in &msgs {
        println!("[{}] {}: {}", msg.timestamp, msg.sender, msg.content);
    }

    Ok(())
}

/// Send a message to a chat thread using the native API.
pub async fn send_message(chat_id: &str, message: &str) -> Result<()> {
    let client = TeamsClient::new().await?;
    send_message_with_client(&client, chat_id, message).await?;
    println!("Message sent.");
    Ok(())
}

/// HTML-escape text for embedding in Teams RichText/Html messages.
pub(crate) fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// A thread's members' MRIs (lowercase), from the chat service.
/// Group chats' own pictures as their threads last said (the stored
/// image's address), by thread.
static THREAD_PICTURES: std::sync::Mutex<
    Option<std::collections::HashMap<String, Option<String>>>,
> = std::sync::Mutex::new(None);

/// Told when a group chat's thread is first read, and whenever its own
/// picture changes (the app checks the chat's picture again).
static THREAD_PICTURE_HOOK: std::sync::OnceLock<PictureHook> = std::sync::OnceLock::new();

type PictureHook = Box<dyn Fn(&str) + Send + Sync>;

/// Set what [`THREAD_PICTURE_HOOK`] calls (once).
pub fn on_thread_picture_changed(f: impl Fn(&str) + Send + Sync + 'static) {
    let _ = THREAD_PICTURE_HOOK.set(Box::new(f));
}

fn remember_thread_picture(thread: &str, picture: Option<String>) {
    let changed = {
        let mut m = THREAD_PICTURES.lock().unwrap_or_else(|e| e.into_inner());
        let m = m.get_or_insert_with(Default::default);
        // (The first time a thread is read counts as a change: the app
        // checks it against the picture it has on disk.)
        m.insert(thread.to_string(), picture.clone()) != Some(picture)
    };
    if changed && let Some(hook) = THREAD_PICTURE_HOOK.get() {
        hook(thread);
    }
}

/// A group chat's own picture (the stored image's address), when it has
/// one; [`thread_member_ids`] reads it.
pub fn thread_picture(thread: &str) -> Option<String> {
    THREAD_PICTURES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|m| m.get(thread).cloned().flatten())
}

pub async fn thread_member_ids(client: &TeamsClient, thread: &str) -> Result<Vec<String>> {
    // (One read shared with the thread's other readers asking meanwhile:
    // a chat's open asked for it three times at once, TASK-0881.)
    let v = super::thread_read::thread_view(client, thread).await?;
    let ids: Vec<String> = v
        .get("members")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .filter_map(|m| {
            m.get("id")
                .and_then(|i| i.as_str())
                .map(|i| i.to_ascii_lowercase())
        })
        .collect();
    tracing::debug!(thread, members = ids.len(), "chat members read");
    remember_members(thread, ids.clone());
    note_title_members(thread, &ids);
    // A group chat's own picture (Teams' Change profile picture): its
    // `picture` property names the stored image ("URL@{address}").
    let picture = v
        .pointer("/properties/picture")
        .and_then(|p| p.as_str())
        .filter(|p| !p.is_empty())
        .map(|p| p.rsplit('@').next().unwrap_or(p).to_string());
    remember_thread_picture(thread, picture);
    // The thread's `cfet` (the chat list's conversations leave it out).
    let cfet = v.pointer("/properties/cfet").is_some_and(|c| {
        c.as_bool()
            .unwrap_or_else(|| c.as_str().is_some_and(|s| s.eq_ignore_ascii_case("true")))
    });
    let mut set = CFET_THREADS.lock().unwrap_or_else(|e| e.into_inner());
    let (set, read) = set.get_or_insert_with(Default::default);
    read.insert(thread.to_string());
    if cfet {
        set.insert(thread.to_string());
    } else {
        set.remove(thread);
    }
    Ok(ids)
}

/// Which of these group chats are external access threads (`cfet`), each
/// thread read once a session (four at a time); for the Store's quick
/// start, which offers no app there.
pub async fn cfet_threads(client: &TeamsClient, chats: &[String]) -> Vec<String> {
    let unread: Vec<&String> = {
        let state = CFET_THREADS.lock().unwrap_or_else(|e| e.into_inner());
        chats
            .iter()
            .filter(|c| c.starts_with("19:") && c.ends_with("@thread.v2"))
            .filter(|c| {
                !state
                    .as_ref()
                    .is_some_and(|(_, read)| read.contains(c.as_str()))
            })
            .collect()
    };
    for chunk in unread.chunks(4) {
        let read =
            futures::future::join_all(chunk.iter().map(|id| thread_member_ids(client, id))).await;
        for (id, r) in chunk.iter().zip(read) {
            if let Err(e) = r {
                tracing::debug!(chat = %id, "chat thread for cfet: {e:#}");
            }
        }
    }
    chats.iter().filter(|c| cfet_thread(c)).cloned().collect()
}

/// Threads whose `cfet` is "true", and every thread read, as
/// `thread_member_ids` read them.
type ThreadSets = (
    std::collections::HashSet<String>,
    std::collections::HashSet<String>,
);
static CFET_THREADS: std::sync::Mutex<Option<ThreadSets>> = std::sync::Mutex::new(None);

fn cfet_thread(thread: &str) -> bool {
    CFET_THREADS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|(s, _)| s.contains(thread))
}

pub(crate) fn remember_members(thread: &str, ids: Vec<String>) {
    KNOWN_MEMBERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Default::default)
        .insert(thread.to_string(), ids);
}

/// Chats' member MRIs (lowercase) as last read, by chat: OST's copy of
/// each chat's roster, as Teams keeps the chat's `memberIds` in its store.
static KNOWN_MEMBERS: std::sync::Mutex<Option<std::collections::HashMap<String, Vec<String>>>> =
    std::sync::Mutex::new(None);

/// Chats' roster versions as the chat list last gave them.
static ROSTER_VERSIONS: std::sync::Mutex<Option<std::collections::HashMap<String, String>>> =
    std::sync::Mutex::new(None);

/// The chat list's roster versions (chat id, version): the members kept for
/// a chat whose roster changed since are dropped (Teams' store takes the
/// chat's new `memberIds` the same way), so its call reads them again.
pub(crate) fn note_roster_versions<'a>(chats: impl IntoIterator<Item = (&'a str, String)>) {
    let mut changed = Vec::new();
    {
        let mut versions = ROSTER_VERSIONS.lock().unwrap_or_else(|e| e.into_inner());
        let versions = versions.get_or_insert_with(Default::default);
        for (id, version) in chats {
            if versions
                .insert(id.to_string(), version.clone())
                .is_some_and(|old| old != version)
            {
                changed.push(id);
            }
        }
    }
    if changed.is_empty() {
        return;
    }
    if let Some(known) = KNOWN_MEMBERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
    {
        for id in changed {
            known.remove(id);
        }
    }
}

/// A chat's members as last read (opening the chat, naming it, its call),
/// without asking the chat service.
pub fn known_member_ids(thread: &str) -> Option<Vec<String>> {
    KNOWN_MEMBERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()?
        .get(thread)
        .cloned()
}

/// A chat member as Teams lists people (the mention picker, the roster).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Member {
    pub mri: String,
    pub name: String,
    pub mail: String,
    /// Whether this is us.
    pub me: bool,
    /// Their address is one they don't let people find (a Teams free
    /// user's `emailsInfo` visibility "Private": Teams' request says "This
    /// person is not sharing their email in Teams.").
    #[serde(default)]
    pub mail_private: bool,
    /// Someone from outside the organization, whom Teams' people labels
    /// mark "(External)": federated, an extended-directory contact, or on
    /// Teams free or Skype (Teams' shouldAddExternalTag).
    #[serde(default)]
    pub external: bool,
}

/// Whether a short-profile record is someone Teams labels "(External)"
/// (shouldAddExternalTag: isFederated, or the type or user type
/// Federated, OrgContact, PendingOrgContact, ExtendedDirectoryUser,
/// TflConsumer or SkypeConsumer).
pub fn is_external_record(r: &serde_json::Value) -> bool {
    const EXTERNAL: [&str; 6] = [
        "federated",
        "orgcontact",
        "pendingorgcontact",
        "extendeddirectoryuser",
        "tflconsumer",
        "skypeconsumer",
    ];
    r["isFederated"].as_bool() == Some(true)
        || ["type", "userType"].iter().any(|k| {
            r[*k]
                .as_str()
                .is_some_and(|t| EXTERNAL.contains(&t.to_ascii_lowercase().as_str()))
        })
}

/// A chat's members with their names and e-mail addresses, us included and
/// marked. Names come as Teams gets them: one `fetchShortProfile` request
/// for the whole roster (guests too); anyone it leaves out is looked up in
/// Graph (`8:orgid:` users). Members with no name are left out.
pub async fn chat_members(client: &TeamsClient, thread: &str) -> Result<Vec<Member>> {
    let me = client
        .self_mri()
        .map(|m| m.to_ascii_lowercase())
        .unwrap_or_default();
    let ids = thread_member_ids(client, thread).await?;
    let records = super::directory::short_profile_records(client, &ids)
        .await
        .unwrap_or_else(|e| {
            tracing::warn!("short profiles unavailable: {e:#}");
            Vec::new()
        });
    // Teams free people's addresses: Teams' work client asks for the one
    // who started a chat with the chat (`invitersToThreads`), which is how
    // a request shows "{name} ({email}) wants to chat with you".
    let mut private: std::collections::HashSet<String> = Default::default();
    let mut inviter_mail: std::collections::HashMap<String, String> = Default::default();
    for r in &records {
        let mri = r["mri"].as_str().unwrap_or_default().to_ascii_lowercase();
        if !crate::identity::is_consumer_mri(&mri) {
            continue;
        }
        // (fetchTflProfiles is the work client's; a personal account's
        // short profiles carry the address already.)
        if client.is_personal() {
            if r["emailPrivate"].as_bool() == Some(true) {
                private.insert(mri.clone());
            }
            continue;
        }
        if r["email"].as_str().is_none_or(str::is_empty)
            && let Some(p) = super::directory::tfl_inviter(client, &mri, thread).await
        {
            if let Some(m) = p["email"].as_str().filter(|m| !m.is_empty()) {
                inviter_mail.insert(mri.clone(), m.to_string());
            }
            if p["emailPrivate"].as_bool() == Some(true) {
                private.insert(mri.clone());
            }
        } else if r["emailPrivate"].as_bool() == Some(true) {
            private.insert(mri.clone());
        }
    }
    let external: std::collections::HashSet<String> = records
        .iter()
        .filter(|r| is_external_record(r))
        .filter_map(|r| r["mri"].as_str().map(str::to_ascii_lowercase))
        .collect();
    let profiles: std::collections::HashMap<String, (String, String)> = records
        .iter()
        .filter_map(|p| {
            let mri = p["mri"].as_str()?.to_ascii_lowercase();
            let name = p["displayName"]
                .as_str()
                .filter(|n| !n.is_empty())?
                .to_string();
            // (A Teams free person's userPrincipalName is their Skype id,
            // `live:.cid.…`, never shown as an address: Teams' request
            // then reads "{name} wants to chat with you".)
            let mail = p["email"]
                .as_str()
                .filter(|m| !m.is_empty())
                .or_else(|| p["userPrincipalName"].as_str().filter(|u| u.contains('@')))
                .unwrap_or_default()
                .to_string();
            Some((mri, (name, mail)))
        })
        .collect();
    let mut out = Vec::new();
    for mri in ids {
        let mut m = Member {
            me: mri == me,
            // (A personal account's client labels people its own way.)
            external: !client.is_personal()
                && (external.contains(&mri) || crate::identity::is_consumer_mri(&mri)),
            ..Default::default()
        };
        if let Some((name, mail)) = profiles.get(&mri) {
            m.name = name.clone();
            m.mail = inviter_mail
                .get(&mri)
                .cloned()
                .unwrap_or_else(|| mail.clone());
            m.mail_private = private.contains(&mri);
        } else if let Some(oid) = crate::identity::work_object_id(&mri)
            && uuid::Uuid::parse_str(oid).is_ok()
            && let Ok(resp) = client
                .graph_get(&format!(
                    "/users/{oid}?$select=displayName,mail,userPrincipalName"
                ))
                .await
            && let Ok(v) = resp.json::<serde_json::Value>().await
        {
            m.name = v["displayName"].as_str().unwrap_or_default().to_string();
            m.mail = v["mail"]
                .as_str()
                .or_else(|| v["userPrincipalName"].as_str())
                .unwrap_or_default()
                .to_string();
        }
        m.mri = mri;
        if !m.name.is_empty() || m.me {
            out.push(m);
        }
    }
    Ok(out)
}

/// Start a group chat with `members` (MRIs such as `8:orgid:<oid>`, you
/// included) and an optional name; returns the new chat's id. This is the
/// chat service call Teams makes when you send the first message of a new
/// group chat.
pub async fn create_group_chat(
    client: &TeamsClient,
    members: &[String],
    topic: &str,
) -> Result<String> {
    if client.is_personal() {
        let me = client.self_mri().unwrap_or_default();
        let others: Vec<String> = members
            .iter()
            .filter(|m| !m.trim().eq_ignore_ascii_case(&me))
            .cloned()
            .collect();
        return start_personal_chat(client, &others, topic, true).await;
    }
    let body = group_chat_body(members, topic)?;
    let url = format!("{}/v1/threads", client.chat_service_url());
    let resp = client.chat_post(&url, &body).await?;
    let location = resp
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let text = resp.text().await.unwrap_or_default();
    thread_id_from_reply(location.as_deref(), &text)
        .context("The chat service didn't say which chat it created")
}

/// Make sure the 1:1 chat with `other` (an `8:orgid:` MRI) exists, creating
/// it as Teams does (`createThread` with a fixed, unique roster) when it
/// doesn't; returns its id.
pub async fn ensure_one_on_one_chat(client: &TeamsClient, me: &str, other: &str) -> Result<String> {
    // Teams free's 1:1 chats are sticky threads; asking for one again
    // hands back the one you have.
    if client.is_personal() {
        return start_personal_chat(client, &[other.to_string()], "", false).await;
    }
    // Work users by object ID; anyone else (a personal account, a bot)
    // by MRI, as the chat service names them.
    let id_of = |m: &str| crate::identity::work_object_id(m).unwrap_or(m).to_string();
    let id = super::directory::one_on_one_chat_id(&id_of(me), &id_of(other));
    ensure_unique_chat(client, &id, me, other, Some("2")).await
}

/// `teams-cli chat-with`: the 1:1 chat with `who`, found or created as
/// Teams does (TASK-0822); prints its id.
pub async fn chat_with(who: &str) -> Result<()> {
    let client = TeamsClient::new().await?;
    println!("{}", chat_with_client(&client, who).await?);
    Ok(())
}

/// The 1:1 chat with `who` (a work account's mail address or sign-in name,
/// or its `8:orgid:<object id>` MRI), found or created as Teams does
/// (`ensure_one_on_one_chat`); its id. Yourself, or someone the directory
/// doesn't have, is refused before any chat request.
pub async fn chat_with_client(client: &TeamsClient, who: &str) -> Result<String> {
    let me = client
        .self_mri()
        .context("No signed-in account (run teams-cli login)")?;
    let who = who.trim();
    let other = if let Some(oid) = crate::identity::work_object_id(who) {
        anyhow::ensure!(
            crate::identity::is_guid(oid),
            "{who} isn't a work account's MRI (8:orgid:<object id>)"
        );
        format!("8:orgid:{}", oid.to_ascii_lowercase())
    } else if who.contains('@') {
        anyhow::ensure!(
            !client.is_personal(),
            "Teams free has no directory to look {who} up in: give their MRI"
        );
        let oid = super::directory::user_id_by_mail(client, who)
            .await
            .with_context(|| format!("Can't find {who} in your organisation's directory"))?;
        anyhow::ensure!(
            crate::identity::is_guid(&oid),
            "The directory gave {who} an id that isn't an object id"
        );
        format!("8:orgid:{}", oid.to_ascii_lowercase())
    } else {
        anyhow::bail!(
            "Give a mail address (someone@example.com) or a work account's MRI (8:orgid:<object id>), not {who:?}"
        );
    };
    anyhow::ensure!(
        !other.eq_ignore_ascii_case(&me),
        "That's you: a 1:1 chat is with someone else"
    );
    ensure_one_on_one_chat(client, &me, &other).await
}

/// Make sure the 1:1 chat `id` between `me` and `other` (a person or a
/// bot, `28:…`) exists, creating it as Teams does when it doesn't.
/// Teams' test call creates its chat with the Echo bot this way (no
/// files index; measured on winpc 2026-11-16).
pub async fn ensure_unique_chat(
    client: &TeamsClient,
    id: &str,
    me: &str,
    other: &str,
    files_index: Option<&str>,
) -> Result<String> {
    let id = id.to_string();
    let url = format!(
        "{}/v1/threads/{}?view=msnp24Equivalent",
        client.chat_service_url(),
        super::path_segment(&id)
    );
    match client.chat_get(&url).await {
        Ok(_) => return Ok(id),
        Err(e) if e.to_string().contains("HTTP 404") => {}
        Err(e) => return Err(e),
    }
    let mut body = serde_json::json!({
        "members": [
            { "id": me.to_ascii_lowercase(), "role": "Admin" },
            { "id": other.to_ascii_lowercase(), "role": "Admin" },
        ],
        "properties": {
            "threadType": "chat",
            "fixedRoster": "true",
            "uniquerosterthread": "true",
        },
    });
    if let Some(index) = files_index {
        body["properties"]["chatFilesIndexId"] = index.into();
    }
    let resp = client
        .chat_post(&format!("{}/v1/threads", client.chat_service_url()), &body)
        .await?;
    let location = resp
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let text = resp.text().await.unwrap_or_default();
    Ok(thread_id_from_reply(location.as_deref(), &text).unwrap_or(id))
}

/// The body of a new 1:1 chat with someone on Teams free, as Teams' worker
/// makes it (`createThread` with one other member who is a consumer):
/// you and them, `fixedRoster` and `isStickyThread` (the chat service
/// refuses `uniquerosterthread` for them: "Consumer users disallowed on
/// uniquerosterthread"), and the chat's files index.
pub fn external_chat_body(me: &str, other: &str) -> serde_json::Value {
    serde_json::json!({
        "members": [
            { "id": me.to_ascii_lowercase(), "role": "Admin" },
            { "id": other, "role": "Admin" },
        ],
        "properties": {
            "threadType": "chat",
            "chatFilesIndexId": "2",
            "fixedRoster": "true",
            "isStickyThread": "true",
        },
    })
}

/// Start (or find again) the 1:1 chat with `other`, someone on Teams free
/// (`8:live:…`): the chat service makes it a thread (`19:uni01_…@thread.v2`)
/// rather than a `…@unq.gbl.spaces` id, and for a sticky thread hands back
/// the one you already have (live check 2026-11-27). Returns its id.
pub async fn start_external_chat(client: &TeamsClient, me: &str, other: &str) -> Result<String> {
    // A personal account starts every chat through Teams free's groups
    // service, with Teams free people and work users alike.
    if client.is_personal() {
        anyhow::ensure!(crate::identity::is_person_mri(other), "Not a person");
        return start_personal_chat(client, &[other.to_string()], "", false).await;
    }
    anyhow::ensure!(
        crate::identity::is_consumer_mri(other),
        "Not a Teams free user"
    );
    let resp = client
        .chat_post(
            &format!("{}/v1/threads", client.chat_service_url()),
            &external_chat_body(me, other),
        )
        .await?;
    let location = resp
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let text = resp.text().await.unwrap_or_default();
    thread_id_from_reply(location.as_deref(), &text)
        .context("The chat service didn't say which chat it made")
}

/// Teams free's groups service token audience.
pub(crate) const PERSONAL_GROUPS_SCOPE: &str =
    "https://groupssvc.fl.teams.microsoft.com/teams.readwrite";

/// A new chat's body for Teams free's groups service, as its web client
/// sends it (captured 2026-11-28): you and the others; a 1:1 chat as
/// `"User"` members of a sticky thread, a group chat as `"Admin"` members
/// with its name, if any, as the topic (`group`: a group chat even with
/// one other person, as the group chat form makes it).
pub fn personal_chat_body(
    me: &str,
    others: &[String],
    topic: &str,
    group: bool,
) -> Result<serde_json::Value> {
    let mut seen = std::collections::HashSet::new();
    let members: Vec<String> = std::iter::once(me.to_string())
        .chain(others.iter().cloned())
        .map(|m| m.trim().to_string())
        .filter(|m| crate::identity::is_person_mri(m) && seen.insert(m.to_ascii_lowercase()))
        .collect();
    anyhow::ensure!(members.len() >= 2, "A chat needs someone else in it");
    let one_on_one = !group && members.len() == 2 && topic.trim().is_empty();
    let role = if one_on_one { "User" } else { "Admin" };
    let mut properties = serde_json::json!({ "threadType": "chat" });
    if one_on_one {
        properties["isStickyThread"] = "true".into();
    } else if !topic.trim().is_empty() {
        properties["topic"] = topic.trim().into();
    }
    Ok(serde_json::json!({
        "members": members.iter().map(|m| serde_json::json!({ "id": m, "role": role })).collect::<Vec<_>>(),
        "properties": properties,
    }))
}

/// Start a chat as Teams free's client does: `POST {groupsServiceV2}/v1/
/// threads` (teams.live.com/api/groups) with the groups service token and
/// the Skype token; its answer is `{"value": {"threadId": …, "membersStatus":
/// […]}}`. A 1:1 chat with someone you already have one with gives that
/// chat back. The person is then added to your contacts, as Teams does
/// (`{mt}/beta/contacts/buddylist/TflContacts/managebuddies`).
pub async fn start_personal_chat(
    client: &TeamsClient,
    others: &[String],
    topic: &str,
    group: bool,
) -> Result<String> {
    let me = client.self_mri().context("No signed-in user")?;
    let body = personal_chat_body(&me, others, topic, group)?;
    let base = client
        .region_endpoint("groupsServiceV2")
        .unwrap_or_else(|| "https://teams.live.com/api/groups".to_string());
    let url = format!("{base}/v1/threads");
    crate::auth::token_hosts::ensure(&url, crate::auth::token_hosts::Audience::Teams)?;
    let token = crate::auth::oauth::access_token_for(PERSONAL_GROUPS_SCOPE).await?;
    let req = client
        .http()
        .post(&url)
        .header("x-ms-client-type", "cdlworker");
    let resp = client
        .middle_tier_auth(req, &token)
        .json(&body)
        .send()
        .await?;
    // The groups service refuses some chats (403 "ChatService request
    // failed": OST Personal 1 with any work user, 2026-11-29, on
    // teams.live.com too, which shows its message as "Failed to send.").
    if resp.status() == reqwest::StatusCode::FORBIDDEN {
        let text = resp.text().await.unwrap_or_default();
        tracing::warn!(
            "new chat refused: 403 {}",
            text.chars().take(200).collect::<String>()
        );
        return Err(ChatRefused.into());
    }
    let v: serde_json::Value = resp.error_for_status().context("New chat")?.json().await?;
    let id = v
        .pointer("/value/threadId")
        .and_then(|i| i.as_str())
        .filter(|i| i.starts_with("19:") && i.ends_with("@thread.v2"))
        .context("The groups service didn't say which chat it made")?
        .to_string();
    if let [other] = others
        && body["properties"]["isStickyThread"] == "true"
        && let Err(e) = add_contact(client, other).await
    {
        tracing::debug!("contact not added: {e:#}");
    }
    Ok(id)
}

/// Teams free's groups service refused to make the chat (403): Teams free
/// shows the first message as "Failed to send." (with Retry and Delete) in
/// the new conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatRefused;

impl std::fmt::Display for ChatRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Failed to send.")
    }
}

impl std::error::Error for ChatRefused {}

/// Whether an error is the groups service refusing a new chat
/// (`ChatRefused`).
pub fn is_chat_refused(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.downcast_ref::<ChatRefused>().is_some())
}

/// Add someone to a personal account's contacts (Teams free's
/// managebuddies, as it does when you start a chat with them).
pub(crate) async fn add_contact(client: &TeamsClient, mri: &str) -> Result<()> {
    let (base, token) = super::tabs::middle_tier(client).await?;
    let name = super::directory::short_profile_records(client, &[mri.to_string()])
        .await
        .ok()
        .and_then(|r| {
            r.first()
                .and_then(|p| p["displayName"].as_str().map(str::to_string))
        })
        .unwrap_or_default();
    let req = client.http().post(format!(
        "{base}/beta/contacts/buddylist/TflContacts/managebuddies?migrationRequested=true&federatedContactsSupported=true&ggEnabled=true&skipBuddylistFetch=true"
    ));
    client
        .middle_tier_auth(req, &token)
        .json(&serde_json::json!({ "add": [{ "mri": mri, "displayName": name }] }))
        .send()
        .await?
        .error_for_status()
        .context("Contacts")?;
    Ok(())
}

fn group_chat_body(members: &[String], topic: &str) -> Result<serde_json::Value> {
    let mut seen = std::collections::HashSet::new();
    let members: Vec<_> = members
        .iter()
        .map(|m| m.trim().to_ascii_lowercase())
        // People, and phone numbers (`4:`): the chat Teams makes when a
        // number is invited into a 1:1 call has the number in it
        // (TASK-0347).
        .filter(|m| {
            (crate::identity::is_person_mri(m) || crate::identity::is_phone_mri(m))
                && seen.insert(m.clone())
        })
        .map(|m| serde_json::json!({ "id": m, "role": "Admin" }))
        .collect();
    if members.len() < 2 {
        anyhow::bail!("A group chat needs at least one other person");
    }
    let mut properties = serde_json::json!({
        "threadType": "chat",
        "fixedRoster": "false",
        "uniquerosterthread": "false",
    });
    if !topic.trim().is_empty() {
        properties["topic"] = serde_json::Value::String(topic.trim().to_string());
    }
    Ok(serde_json::json!({ "members": members, "properties": properties }))
}

/// The new thread's id, from the reply's Location header
/// (`…/v1/threads/19:…@thread.v2`) or its JSON body (`{"id": …}`).
fn thread_id_from_reply(location: Option<&str>, body: &str) -> Option<String> {
    let valid = |id: &str| id.starts_with("19:") && id.contains("@thread");
    if let Some(id) = location.and_then(|l| l.rsplit("/threads/").next()) {
        let id = id.split(['?', '/']).next().unwrap_or_default();
        if valid(id) {
            return Some(id.to_string());
        }
    }
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let id = v.get("id")?.as_str()?;
    valid(id).then(|| id.to_string())
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod external_label_tests {
    use super::is_external_record;
    use serde_json::json;

    #[test]
    fn external_people_are_teams_labels() {
        assert!(is_external_record(&json!({"isFederated": true})));
        assert!(is_external_record(&json!({"type": "Federated"})));
        assert!(is_external_record(&json!({"userType": "TflConsumer"})));
        assert!(is_external_record(&json!({"userType": "OrgContact"})));
        assert!(!is_external_record(
            &json!({"type": "ADUser", "userType": "Member"})
        ));
        assert!(!is_external_record(&json!({"userType": "Guest"})));
    }

    #[test]
    fn a_one_on_one_with_a_phone_number_is_an_sms_chat() {
        use super::is_sms_chat;
        let m = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let me = "8:orgid:00000000-0000-0000-0000-000000000001";
        assert!(is_sms_chat(true, false, &m(&[me, "4:+18055550100"])));
        // Not a group, not a chat with no phone number, not with someone on
        // Teams free in it, not on a personal account.
        assert!(!is_sms_chat(false, false, &m(&[me, "4:+18055550100"])));
        assert!(!is_sms_chat(
            true,
            false,
            &m(&[me, "8:orgid:00000000-0000-0000-0000-000000000002"])
        ));
        assert!(!is_sms_chat(
            true,
            false,
            &m(&[me, "4:+18055550100", "8:live:.cid.5310ca1"])
        ));
        assert!(!is_sms_chat(
            true,
            true,
            &m(&["8:live:.cid.1", "4:+18055550100"])
        ));
        assert!(!is_sms_chat(true, false, &[]));
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod group_chat_tests {
    use super::*;

    #[test]
    fn teams_free_call_logs_are_not_chats() {
        let calllogs: std::collections::HashMap<String, serde_json::Value> =
            serde_json::from_value(serde_json::json!({"threadType": "streamofcalllogs"})).unwrap();
        assert!(is_system_stream("19:x@thread.v2", Some(&calllogs)));
        assert!(is_system_stream("19:stream01_detyhk@thread.v2", None));
        let chat: std::collections::HashMap<String, serde_json::Value> =
            serde_json::from_value(serde_json::json!({"threadType": "chat"})).unwrap();
        assert!(!is_system_stream("19:uni01_abc@thread.v2", Some(&chat)));
    }

    #[test]
    fn group_chats_need_two_distinct_members() {
        let me = "8:orgid:aaaa".to_string();
        assert!(group_chat_body(&[me.clone(), me.clone()], "").is_err());
        let b = group_chat_body(
            &[
                me.clone(),
                "8:orgid:BBBB".into(),
                "bogus".into(),
                "8:live:.cid.c".into(),
                "28:bot".into(),
            ],
            " Team ",
        )
        .unwrap();
        // People of any kind of account; not bots or junk.
        assert_eq!(b["members"].as_array().unwrap().len(), 3);
        assert_eq!(b["members"][2]["id"], "8:live:.cid.c");
        assert_eq!(b["members"][1]["id"], "8:orgid:bbbb");
        assert_eq!(b["properties"]["topic"], "Team");
        assert_eq!(b["properties"]["threadType"], "chat");
        // A number invited into a 1:1 call is a member of its group chat.
        let call = group_chat_body(
            &[
                me.clone(),
                "8:orgid:bbbb".into(),
                "4:+18055550100".into(),
                "4:".into(),
                // What Teams' picker makes of "john.doe": not a number.
                "4:5646.363".into(),
            ],
            "",
        )
        .unwrap();
        assert_eq!(
            call["members"],
            serde_json::json!([
                { "id": "8:orgid:aaaa", "role": "Admin" },
                { "id": "8:orgid:bbbb", "role": "Admin" },
                { "id": "4:+18055550100", "role": "Admin" }
            ])
        );
    }

    #[test]
    fn a_refused_new_chat_is_told_apart() {
        let refused = anyhow::Error::from(ChatRefused).context("New chat");
        assert!(is_chat_refused(&refused));
        assert_eq!(ChatRefused.to_string(), "Failed to send.");
        assert!(!is_chat_refused(&anyhow::anyhow!("403 Forbidden")));
    }

    #[test]
    fn chat_requests_and_teams_free_one_on_ones_are_recognised() {
        // ost-test1's request from OST Personal 2 and OST Test 2's
        // accepted chat with them (the chat service's list, 2026-11-27).
        let request = serde_json::json!({
            "id": "19:uni01_dsnpahgaglgokpbmo7a77ouadegypeikx3eqrrbiiz7pek6idxha@thread.v2",
            "memberProperties": {"isReader": false, "relationshipState": {"hasImpersonation": "null", "inQuarantine": true}, "role": "User"},
            "properties": {"addedBy": "8:live:.cid.ca2738c364862c6"},
            "threadProperties": {"productThreadType": "OneToOneChat", "threadType": "chat"}
        });
        assert!(is_chat_request(&request));
        let mut accepted = request.clone();
        accepted["memberProperties"]["relationshipState"]["inQuarantine"] = false.into();
        assert!(!is_chat_request(&accepted));
        // The same as a JSON string, and Teams' conversation status.
        let s = serde_json::json!({"memberProperties": {"relationshipState": "{\"inQuarantine\":true}"}});
        assert!(is_chat_request(&s));
        let pending =
            serde_json::json!({"properties": {"conversationstatus": "AcceptPendingRecipient"}});
        assert!(is_chat_request(&pending));
        assert!(!is_chat_request(
            &serde_json::json!({"id": "19:x@thread.v2"})
        ));
        let thread: std::collections::HashMap<String, serde_json::Value> =
            serde_json::from_value(request["threadProperties"].clone()).unwrap();
        assert!(is_one_on_one_thread(&thread));
        let group: std::collections::HashMap<String, serde_json::Value> =
            serde_json::from_value(serde_json::json!({"threadType": "chat"})).unwrap();
        assert!(!is_one_on_one_thread(&group));
        let sticky: std::collections::HashMap<String, serde_json::Value> = serde_json::from_value(
            serde_json::json!({"threadType": "chat", "isStickyThread": "true"}),
        )
        .unwrap();
        assert!(is_one_on_one_thread(&sticky));
    }

    #[test]
    fn a_request_is_named_after_its_sender() {
        // OST Personal 2's request from OST Personal 1 (2026-11-28).
        let c = serde_json::json!({"lastMessage": {"from": "https://msgapi.teams.live.com/v1/users/ME/contacts/8:live:.cid.77ac230600c33285", "imdisplayname": "OST Personal 1"}});
        assert_eq!(
            sender_name_unless(&c, "8:live:.cid.ca2738c364862c6").as_deref(),
            Some("OST Personal 1")
        );
        assert_eq!(sender_name_unless(&c, "8:live:.cid.77ac230600c33285"), None);
        assert_eq!(
            sender_name_if(&c, "8:live:.cid.77ac230600c33285").as_deref(),
            Some("OST Personal 1")
        );
        assert_eq!(sender_name_if(&c, "8:live:.cid.ca2738c364862c6"), None);
    }

    #[test]
    fn personal_chats_are_made_as_teams_free_makes_them() {
        let me = "8:live:.cid.77ac230600c33285";
        let p2 = "8:live:.cid.ca2738c364862c6".to_string();
        let t3 = "8:orgid:01c4860d-5776-4b16-8736-6a739fcc8b34".to_string();
        let one = personal_chat_body(me, std::slice::from_ref(&p2), "", false).unwrap();
        assert_eq!(
            one,
            serde_json::json!({"members":[{"id":me,"role":"User"},{"id":p2,"role":"User"}],"properties":{"threadType":"chat","isStickyThread":"true"}})
        );
        let group =
            personal_chat_body(me, &[p2.clone(), t3.clone(), p2.clone()], "", true).unwrap();
        assert_eq!(
            group,
            serde_json::json!({"members":[{"id":me,"role":"Admin"},{"id":p2,"role":"Admin"},{"id":t3,"role":"Admin"}],"properties":{"threadType":"chat"}})
        );
        let named = personal_chat_body(me, std::slice::from_ref(&p2), " Plans ", false).unwrap();
        assert_eq!(named["properties"]["topic"], "Plans");
        assert_eq!(named["members"][1]["role"], "Admin");
        assert!(personal_chat_body(me, &[me.to_string()], "", false).is_err());
    }

    #[test]
    fn teams_free_chats_are_made_as_sticky_threads() {
        let b = external_chat_body("8:orgid:ABC", "8:live:.cid.ca2738c364862c6");
        assert_eq!(b["members"][0]["id"], "8:orgid:abc");
        assert_eq!(b["members"][1]["id"], "8:live:.cid.ca2738c364862c6");
        assert_eq!(b["properties"]["isStickyThread"], "true");
        assert_eq!(b["properties"]["fixedRoster"], "true");
        assert!(b["properties"].get("uniquerosterthread").is_none());
    }

    // TASK-0911 AC #4: Teams' RSVP flags from ECS, each one ECS doesn't set
    // from Teams' own value; a threshold it can't read keeps chats out of v2.
    #[test]
    fn rsvp_flags_come_from_ecs_else_teams_own_values() {
        let none = |_: &str, _: &str| None;
        assert_eq!(
            rsvp_settings_from(&none, RsvpSettings::DEFAULT),
            RsvpSettings::DEFAULT
        );
        // (A personal account's own values: legacy without ECS.)
        let personal = rsvp_settings_from(&none, RsvpSettings::DEFAULT_PERSONAL);
        assert_eq!(rsvp_mode(&personal, Some(1)), RsvpMode::Legacy);
        assert_eq!(rsvp_mode(&RsvpSettings::DEFAULT, Some(1)), RsvpMode::V1);
        let set = |ns: &str, key: &str| match (ns, key) {
            ("meetingConversation", "enableMeetingChatNotificationRSVPv2") => {
                Some(serde_json::json!(true))
            }
            ("meetingConversation", "enableMeetingChatNotificationRSVPv2Declined") => {
                Some(serde_json::json!("true"))
            }
            ("meetingConversation", "rsvpV2MessageTimeThreshold") => {
                Some(serde_json::json!(1_700_000_000_000_i64))
            }
            ("chat", "enableRSVPBasedMeetingChatNotifications") => Some(serde_json::json!(false)),
            _ => None,
        };
        assert_eq!(
            rsvp_settings_from(&set, RsvpSettings::DEFAULT),
            RsvpSettings {
                v2: true,
                v2_declined: true,
                v2_threshold_ms: Some(1_700_000_000_000),
                rsvp_based: false,
                ..RsvpSettings::DEFAULT
            }
        );
        for bad in [
            serde_json::json!("soon"),
            serde_json::json!(-1),
            serde_json::json!(1.5),
        ] {
            let get = |ns: &str, key: &str| {
                (ns == "meetingConversation" && key == "rsvpV2MessageTimeThreshold")
                    .then(|| bad.clone())
            };
            assert_eq!(
                rsvp_settings_from(&get, RsvpSettings::DEFAULT).v2_threshold_ms,
                None,
                "{bad}"
            );
        }
    }

    // Codex on #823: a list decided before ECS loaded is read again when
    // ECS's RSVP flags differ from the ones it used; not before any list,
    // nor when they're the same.
    #[test]
    fn a_list_is_read_again_when_ecs_changes_its_rsvp_flags() {
        let v2 = RsvpSettings {
            v2: true,
            ..RsvpSettings::DEFAULT
        };
        assert!(rsvp_settings_changed(Some(RsvpSettings::DEFAULT), v2));
        assert!(!rsvp_settings_changed(Some(v2), v2));
        assert!(!rsvp_settings_changed(None, v2));
    }

    // TASK-0911 AC #4: a chat's mode (Teams' p6) from the flags and its last
    // message's time.
    #[test]
    fn a_meeting_chats_rsvp_mode_is_teams_p6() {
        let s = RsvpSettings {
            v2: true,
            v2_declined: false,
            v2_threshold_ms: Some(1000),
            rsvp_based: true,
            ..RsvpSettings::DEFAULT
        };
        assert_eq!(rsvp_mode(&s, Some(1001)), RsvpMode::V2);
        // At or before the threshold, or with no last message: v1.
        assert_eq!(rsvp_mode(&s, Some(1000)), RsvpMode::V1);
        assert_eq!(rsvp_mode(&s, None), RsvpMode::V1);
        let declined = RsvpSettings {
            v2_declined: true,
            ..s
        };
        assert_eq!(rsvp_mode(&declined, Some(1001)), RsvpMode::V2Declined);
        // An invalid threshold, or v2 off: v1, or legacy without RSVP-based
        // notifications.
        let invalid = RsvpSettings {
            v2_threshold_ms: None,
            ..s
        };
        assert_eq!(rsvp_mode(&invalid, Some(1001)), RsvpMode::V1);
        let off = RsvpSettings { v2: false, ..s };
        assert_eq!(rsvp_mode(&off, Some(1001)), RsvpMode::V1);
        let legacy = RsvpSettings {
            rsvp_based: false,
            ..off
        };
        assert_eq!(rsvp_mode(&legacy, Some(1001)), RsvpMode::Legacy);
    }

    // TASK-0911 AC #4: Teams' meeting-chat mute in each mode (module 141703's
    // tD, default settings), and its declined rule (lb) in v1 and v2 only.
    #[test]
    fn a_meeting_chat_is_muted_as_its_mode_has_it() {
        use RsvpMode::*;
        let cases: [(Option<&str>, [bool; 4]); 7] = [
            //                [V2,    V2Declined, V1,   Legacy] (someone else's chat)
            (Some("Accepted"), [false, false, false, true]),
            (Some("Tentative"), [false, false, true, true]),
            (Some("Follow"), [false, false, true, true]),
            (Some("None"), [true, true, true, true]),
            (Some("NotResponded"), [true, true, true, true]),
            (Some("Declined"), [true, true, true, true]),
            (None, [true, true, true, true]),
        ];
        for (rsvp, want) in cases {
            for (mode, muted) in [V2, V2Declined, V1, Legacy].into_iter().zip(want) {
                assert_eq!(
                    meeting_chat_muted_in(mode, false, rsvp),
                    muted,
                    "{mode:?} {rsvp:?}"
                );
            }
            // Yours: never muted in v1 or v2; muted in legacy.
            for mode in [V2, V2Declined, V1] {
                assert!(
                    !meeting_chat_muted_in(mode, true, rsvp),
                    "{mode:?} {rsvp:?}"
                );
            }
            assert!(meeting_chat_muted_in(Legacy, true, rsvp));
        }
        // The alerts property still decides first, in every mode.
        for mode in [V2, V2Declined, V1, Legacy] {
            assert!(!chat_muted(Some(false), true, mode, false, None));
            assert!(chat_muted(Some(true), true, mode, true, Some("Accepted")));
            assert!(!chat_muted(None, false, mode, false, None));
        }
        // A declined meeting's chat is hidden in v1 and v2 only.
        for (mode, hidden) in [(V2, true), (V1, true), (V2Declined, false), (Legacy, false)] {
            assert_eq!(
                declined_meeting_hidden_in(mode, Some("Declined"), 0, 0),
                hidden,
                "{mode:?}"
            );
        }
    }

    // TASK-0911: Teams 26334 mutes a meeting chat whose alerts say nothing
    // unless you made its thread or answered Accepted, Tentative or Follow
    // (module 141703's tD, v2 mode, default settings), and its badge leaves
    // muted chats out. OST Test 2's four chats of 2026-12-20 (thread reads):
    #[test]
    fn a_meeting_chat_is_muted_as_teams_has_it() {
        // "Meeting with OST Test 3": made by someone else, no RSVP: muted.
        assert!(chat_muted(None, true, RsvpMode::V2, false, None));
        // "OST declined meeting check": someone else's, RSVP None: muted.
        assert!(chat_muted(None, true, RsvpMode::V2, false, Some("None")));
        // "Quarterly all-hands": yours, no RSVP: not muted.
        assert!(!chat_muted(None, true, RsvpMode::V2, true, None));
        // "Meeting with OST Test 2": yours, alerts "true": not muted.
        assert!(!chat_muted(
            alerts_muted(Some("true")),
            true,
            RsvpMode::V2,
            true,
            None
        ));
        // Yours with RSVP None: not muted.
        assert!(!chat_muted(None, true, RsvpMode::V2, true, Some("None")));
        // Someone else's, answered: Accepted, Tentative, Follow not muted;
        // Declined muted.
        for (rsvp, muted) in [
            ("Accepted", false),
            ("Tentative", false),
            ("Follow", false),
            ("Declined", true),
        ] {
            assert_eq!(
                chat_muted(None, true, RsvpMode::V2, false, Some(rsvp)),
                muted,
                "{rsvp}"
            );
        }
        // The alerts property decides when it says: "true" unmutes
        // someone else's unanswered meeting chat, "false" mutes your own;
        // the sync's isMuted stands in when the list has no alerts.
        assert!(!chat_muted(
            alerts_muted(Some("true")),
            true,
            RsvpMode::V2,
            false,
            None
        ));
        assert!(chat_muted(
            alerts_muted(Some("false")),
            true,
            RsvpMode::V2,
            true,
            Some("Accepted")
        ));
        assert!(!chat_muted(
            alerts_muted(None).or(Some(false)),
            true,
            RsvpMode::V2,
            false,
            None
        ));
        assert!(chat_muted(
            alerts_muted(None).or(Some(true)),
            false,
            RsvpMode::V2,
            false,
            None
        ));
        // A chat that isn't a meeting chat: only its alerts mute it.
        assert!(!chat_muted(None, false, RsvpMode::V2, false, None));
    }

    // TASK-0924: Teams 26334 reads your meeting-chat notification settings
    // from your chatSettings through its preferences merge (module 96102),
    // onto its defaults (module 397687).
    // TASK-0931: the Meetings card's meeting-chat controls as Teams 26334's
    // Settings shows them for the RSVP flags (settings-app's rR / rM).
    #[test]
    fn the_meeting_chat_card_is_teams_for_the_flags() {
        use MeetingChatCard::*;
        let flags = |n: bool, i: bool, v2: bool, declined: bool, fallback: bool| RsvpSettings {
            chat_notifications: n,
            rsvp_dropdowns: i,
            v2,
            v2_declined: declined,
            v2_follow_fallback: fallback,
            ..RsvpSettings::DEFAULT
        };
        // The checkboxes need meeting-chat notifications and v2.
        assert_eq!(
            meeting_chat_card(&flags(true, true, true, false, false)),
            Checkboxes {
                declined: false,
                follow_fallback: false
            }
        );
        assert_eq!(
            meeting_chat_card(&flags(true, false, true, true, true)),
            Checkboxes {
                declined: true,
                follow_fallback: true
            }
        );
        // Else the two dropdowns with rsvpBasedDropdowns (meeting-chat
        // notifications or not, v2 or not), else the one with meeting-chat
        // notifications, else none.
        assert_eq!(
            meeting_chat_card(&flags(true, true, false, true, true)),
            TwoDropdowns
        );
        assert_eq!(
            meeting_chat_card(&flags(false, true, true, false, false)),
            TwoDropdowns
        );
        assert_eq!(
            meeting_chat_card(&flags(true, false, false, false, false)),
            OneDropdown
        );
        assert_eq!(
            meeting_chat_card(&flags(false, false, true, false, false)),
            None
        );
        // Teams 26334's prod defaults: the two dropdowns (OST Test 2's
        // Teams, 2026-12-21); Teams free's: the one.
        assert_eq!(meeting_chat_card(&RsvpSettings::DEFAULT), TwoDropdowns);
        assert_eq!(
            meeting_chat_card(&RsvpSettings::DEFAULT_PERSONAL),
            OneDropdown
        );
    }

    #[test]
    fn the_meeting_chat_card_shows_your_settings_as_teams_reads_them() {
        use serde_json::json;
        let card = MeetingChatCard::Checkboxes {
            declined: true,
            follow_fallback: false,
        };
        let v = meeting_chat_card_json(card, &json!(null));
        assert_eq!(v["layout"], "checkboxes");
        assert_eq!(
            (v["declined"].as_bool(), v["followFallback"].as_bool()),
            (Some(true), Some(false))
        );
        // Teams' defaults, all eight.
        assert_eq!(
            v["values"],
            json!({
                "meetingChatNotification": MEETINGS_USER_PARTICIPATES_IN,
                "meetingChatNotificationForAcceptedMeetings": MEETINGS_USER_IS_INVITED_TO,
                "meetingChatNotificationForTentativeMeetings": MEETINGS_USER_PARTICIPATES_IN,
                "meetingChatNotificationRSVPv2Accepted": true,
                "meetingChatNotificationRSVPv2Tentative": true,
                "meetingChatNotificationRSVPv2Follow": true,
                "meetingChatNotificationRSVPv2NoResponse": false,
                "meetingChatNotificationRSVPv2Declined": false,
            })
        );
        // Yours through Teams' merge: a short name and a derived switch.
        let v = meeting_chat_card_json(
            MeetingChatCard::TwoDropdowns,
            &json!({"meetingChatNotificationForTentativeMeetings": "all"}),
        );
        assert_eq!(v["layout"], "two");
        assert_eq!(
            v["values"]["meetingChatNotificationForTentativeMeetings"],
            MEETINGS_USER_IS_INVITED_TO
        );
        assert_eq!(v["values"]["meetingChatNotificationRSVPv2NoResponse"], true);
        assert_eq!(
            meeting_chat_card_json(MeetingChatCard::OneDropdown, &json!({}))["layout"],
            "one"
        );
        assert_eq!(
            meeting_chat_card_json(MeetingChatCard::None, &json!({}))["layout"],
            "none"
        );
    }

    #[test]
    fn meeting_chat_settings_are_read_as_teams_merges_them() {
        use serde_json::json;
        let read = |v: serde_json::Value| MeetingChatSettings::from_chat_settings(&v);
        let d = MeetingChatSettings::default();
        assert_eq!(read(json!(null)), d);
        assert_eq!(read(json!({})), d);
        assert_eq!(
            (d.meeting_chat_notification, d.for_accepted, d.for_tentative),
            (
                MEETINGS_USER_PARTICIPATES_IN,
                MEETINGS_USER_IS_INVITED_TO,
                MEETINGS_USER_PARTICIPATES_IN
            )
        );
        assert_eq!(
            (d.accepted, d.tentative, d.follow, d.no_response, d.declined),
            (true, true, true, false, false)
        );
        // Each v1 value: Teams' names stand, the short names stand for
        // them, anything else leaves the default.
        let v1 = |key: &str, value: serde_json::Value| {
            let s = read(json!({ key: value }));
            match key {
                "meetingChatNotification" => s.meeting_chat_notification,
                "meetingChatNotificationForAcceptedMeetings" => s.for_accepted,
                _ => s.for_tentative,
            }
        };
        for (key, default) in [
            ("meetingChatNotification", MEETINGS_USER_PARTICIPATES_IN),
            (
                "meetingChatNotificationForAcceptedMeetings",
                MEETINGS_USER_IS_INVITED_TO,
            ),
            (
                "meetingChatNotificationForTentativeMeetings",
                MEETINGS_USER_PARTICIPATES_IN,
            ),
        ] {
            for (value, want) in [
                (
                    json!(MEETINGS_USER_IS_INVITED_TO),
                    MEETINGS_USER_IS_INVITED_TO,
                ),
                (
                    json!(MEETINGS_USER_PARTICIPATES_IN),
                    MEETINGS_USER_PARTICIPATES_IN,
                ),
                (json!(MEETINGS_MANUALLY_UNMUTED), MEETINGS_MANUALLY_UNMUTED),
                (json!("all"), MEETINGS_USER_IS_INVITED_TO),
                (json!("participated"), MEETINGS_USER_PARTICIPATES_IN),
                (json!("none"), MEETINGS_MANUALLY_UNMUTED),
                (json!("VOICE_CALL"), "VOICE_CALL"),
                (json!("Unmute"), default),
                (json!(""), default),
                (json!(true), default),
                (json!(null), default),
            ] {
                assert_eq!(v1(key, value.clone()), want, "{key}: {value}");
            }
        }
        // Each v2 switch as saved, by JavaScript's truth (null: not saved).
        type Switch = fn(&MeetingChatSettings) -> bool;
        let switches: [(&str, Switch); 5] = [
            ("meetingChatNotificationRSVPv2Accepted", |s| s.accepted),
            ("meetingChatNotificationRSVPv2Tentative", |s| s.tentative),
            ("meetingChatNotificationRSVPv2Follow", |s| s.follow),
            ("meetingChatNotificationRSVPv2NoResponse", |s| s.no_response),
            ("meetingChatNotificationRSVPv2Declined", |s| s.declined),
        ];
        for (key, get) in switches {
            for (value, on) in [
                (json!(true), true),
                (json!(false), false),
                (json!(1), true),
                (json!(0), false),
                (json!("false"), true),
                (json!(""), false),
            ] {
                assert_eq!(get(&read(json!({ key: value }))), on, "{key}: {value}");
            }
            assert_eq!(get(&read(json!({ key: null }))), get(&d), "{key}: null");
        }
        // Not saved: Accepted from the accepted meetings' value (Unmute or
        // not), Tentative and NoResponse from the tentative meetings' when
        // it's Unmute or Mute.
        let accepted =
            |v: &str| read(json!({"meetingChatNotificationForAcceptedMeetings": v})).accepted;
        assert!(accepted(MEETINGS_USER_IS_INVITED_TO));
        assert!(accepted("all"));
        assert!(!accepted(MEETINGS_USER_PARTICIPATES_IN));
        assert!(!accepted(MEETINGS_MANUALLY_UNMUTED));
        let tentative = |v: &str| {
            let s = read(json!({"meetingChatNotificationForTentativeMeetings": v}));
            (s.tentative, s.no_response)
        };
        assert_eq!(tentative(MEETINGS_USER_IS_INVITED_TO), (true, true));
        assert_eq!(tentative(MEETINGS_MANUALLY_UNMUTED), (false, false));
        assert_eq!(tentative(MEETINGS_USER_PARTICIPATES_IN), (true, false));
        assert_eq!(tentative("none"), (false, false));
        // A saved switch wins over the v1 value.
        let s = read(json!({
            "meetingChatNotificationForAcceptedMeetings": MEETINGS_MANUALLY_UNMUTED,
            "meetingChatNotificationRSVPv2Accepted": true,
            "meetingChatNotificationForTentativeMeetings": MEETINGS_USER_IS_INVITED_TO,
            "meetingChatNotificationRSVPv2NoResponse": false,
        }));
        assert_eq!(
            (s.accepted, s.tentative, s.no_response),
            (true, true, false)
        );
        // Follow and Declined never follow the v1 values.
        let s = read(json!({
            "meetingChatNotificationForAcceptedMeetings": MEETINGS_MANUALLY_UNMUTED,
            "meetingChatNotificationForTentativeMeetings": MEETINGS_USER_IS_INVITED_TO,
        }));
        assert_eq!((s.follow, s.declined), (true, false));
    }

    // TASK-0924 with TASK-0911's modes: each mode reads its own settings.
    // OST Test 2's live check (2026-12-21, v1 mode): Teams saved the
    // tentative meetings' value Unmute with the v2 switches as its merge
    // held them (NoResponse off); Teams unmuted the unanswered meeting
    // chats, as v1 reads the tentative meetings' value.
    #[test]
    fn the_meeting_chat_mute_follows_your_settings_in_each_mode() {
        use RsvpMode::*;
        use serde_json::json;
        let rsvps = [
            None,
            Some("None"),
            Some("Accepted"),
            Some("Tentative"),
            Some("Follow"),
            Some("Declined"),
        ];
        let muted = |mode: RsvpMode| rsvps.map(|r| meeting_chat_muted_in(mode, false, r));
        let yours = |mode: RsvpMode| rsvps.map(|r| meeting_chat_muted_in(mode, true, r));
        // The live check's save.
        set_meeting_chat_settings(&json!({
            "meetingChatNotification": MEETINGS_USER_PARTICIPATES_IN,
            "meetingChatNotificationForAcceptedMeetings": MEETINGS_USER_IS_INVITED_TO,
            "meetingChatNotificationForTentativeMeetings": MEETINGS_USER_IS_INVITED_TO,
            "meetingChatNotificationRSVPv2Accepted": true,
            "meetingChatNotificationRSVPv2Declined": false,
            "meetingChatNotificationRSVPv2Follow": true,
            "meetingChatNotificationRSVPv2NoResponse": false,
            "meetingChatNotificationRSVPv2Tentative": true,
        }));
        assert_eq!(muted(V1), [false, false, false, false, true, true]);
        assert_eq!(muted(V2), [true, true, false, false, false, true]);
        // v1: accepted meetings by their own value.
        set_meeting_chat_settings(&json!({
            "meetingChatNotificationForAcceptedMeetings": MEETINGS_MANUALLY_UNMUTED,
        }));
        assert_eq!(muted(V1), [true, true, true, true, true, true]);
        assert_eq!(yours(V1), [false; 6]);
        // legacy: by meetingChatNotification, yours too.
        set_meeting_chat_settings(&json!({}));
        assert_eq!(yours(Legacy), [true; 6]);
        set_meeting_chat_settings(&json!({
            "meetingChatNotification": MEETINGS_USER_IS_INVITED_TO,
        }));
        assert_eq!(yours(Legacy), [false; 6]);
        assert_eq!(muted(Legacy), [false; 6]);
        // v2Declined: a declined meeting's chat by its own switch; v2 mutes
        // it whatever the switch says.
        set_meeting_chat_settings(&json!({"meetingChatNotificationRSVPv2Declined": true}));
        assert_eq!(muted(V2Declined), [true, true, false, false, false, false]);
        assert_eq!(muted(V2), [true, true, false, false, false, true]);
        assert_eq!(yours(V2Declined), [false; 6]);
        set_meeting_chat_settings(&json!(null));
        assert_eq!(muted(V2Declined), [true, true, false, false, false, true]);
        // A row's mode back from its name.
        for mode in [Legacy, V1, V2, V2Declined] {
            assert_eq!(RsvpMode::from_name(mode.name()), mode);
        }
        assert_eq!(RsvpMode::from_name(""), V2);
    }

    #[test]
    fn the_meeting_chat_mute_follows_your_settings() {
        use serde_json::json;
        let rsvps = [
            None,
            Some("None"),
            Some("Accepted"),
            Some("Tentative"),
            Some("Follow"),
            Some("Declined"),
        ];
        let muted = || rsvps.map(|r| meeting_chat_muted_by_default(false, r));
        // Teams' defaults until yours are handed over.
        assert_eq!(muted(), [true, true, false, false, false, true]);
        // Each switch off (on for NoResponse and Declined): only its RSVP's
        // mute changes; a declined meeting's chat stays muted (v2 mode).
        for (key, expect) in [
            (
                "meetingChatNotificationRSVPv2Accepted",
                [true, true, true, false, false, true],
            ),
            (
                "meetingChatNotificationRSVPv2Tentative",
                [true, true, false, true, false, true],
            ),
            (
                "meetingChatNotificationRSVPv2Follow",
                [true, true, false, false, true, true],
            ),
        ] {
            assert!(set_meeting_chat_settings(&json!({ key: false })), "{key}");
            assert_eq!(muted(), expect, "{key} off");
        }
        assert!(set_meeting_chat_settings(
            &json!({"meetingChatNotificationRSVPv2NoResponse": true})
        ));
        assert_eq!(muted(), [false, false, false, false, false, true]);
        assert!(set_meeting_chat_settings(
            &json!({"meetingChatNotificationRSVPv2Declined": true})
        ));
        assert_eq!(muted(), [true, true, false, false, false, true]);
        // Through the v1 values when no switch is saved.
        assert!(set_meeting_chat_settings(&json!({
            "meetingChatNotificationForAcceptedMeetings": MEETINGS_MANUALLY_UNMUTED,
            "meetingChatNotificationForTentativeMeetings": MEETINGS_USER_IS_INVITED_TO,
        })));
        assert_eq!(muted(), [false, false, true, false, false, true]);
        assert_eq!(
            meeting_chat_setting("meetingChatNotificationForAcceptedMeetings"),
            MEETINGS_MANUALLY_UNMUTED
        );
        assert_eq!(
            meeting_chat_setting("meetingChatNotificationForTentativeMeetings"),
            MEETINGS_USER_IS_INVITED_TO
        );
        assert_eq!(
            meeting_chat_setting("meetingChatNotification"),
            MEETINGS_USER_PARTICIPATES_IN
        );
        assert_eq!(meeting_chat_setting("mruChatHeaderCallOption"), "");
        // A meeting chat you made, or one whose alerts say, isn't by them.
        assert!(!meeting_chat_muted_by_default(true, Some("Accepted")));
        assert!(!chat_muted(
            alerts_muted(Some("true")),
            true,
            RsvpMode::V2,
            false,
            Some("Accepted")
        ));
        assert!(chat_muted(
            None,
            true,
            RsvpMode::V2,
            false,
            Some("Accepted")
        ));
        // The same again: no change; none (null): the defaults again.
        assert!(!set_meeting_chat_settings(&json!({
            "meetingChatNotificationForAcceptedMeetings": "none",
            "meetingChatNotificationForTentativeMeetings": "all",
        })));
        assert!(set_meeting_chat_settings(&json!(null)));
        assert_eq!(muted(), [true, true, false, false, false, true]);
        assert!(!set_meeting_chat_settings(
            &json!({"meetingChatNotificationRSVPv2Accepted": true})
        ));
    }

    #[test]
    fn a_declined_meeting_chat_is_hidden_until_shown_again() {
        let props = |info: &str, unhid: Option<&str>| {
            let mut m = std::collections::HashMap::new();
            m.insert(
                "meetingInfo".to_string(),
                serde_json::Value::String(info.into()),
            );
            if let Some(u) = unhid {
                m.insert(
                    "lastMeetingUnhideTime".to_string(),
                    serde_json::Value::String(u.into()),
                );
            }
            m
        };
        // Declined, never unhidden: hidden.
        assert!(declined_meeting_hidden(Some("Declined"), 0, 0));
        // Someone posts after you declined: still hidden, as in Teams (the
        // last message's time isn't part of the rule).
        let declined = props(r#"{"rsvpStatus":"Declined"}"#, None);
        assert_eq!(
            super::meeting_rsvp("19:meeting_x@thread.v2", Some(&declined)),
            (Some("Declined".into()), 0)
        );
        assert!(declined_meeting_hidden(Some("Declined"), 0, 0));
        // Unhidden (you sent, unmuted or joined): shown, whatever is said
        // after; hidden again only if its history is hidden after that.
        let unhid = props(r#"{"rsvpStatus":"Declined"}"#, Some("200"));
        assert_eq!(
            super::meeting_rsvp("19:meeting_x@thread.v2", Some(&unhid)),
            (Some("Declined".into()), 200)
        );
        assert!(!declined_meeting_hidden(Some("Declined"), 200, 0));
        assert!(declined_meeting_hidden(Some("Declined"), 200, 300));
        // Accepted, tentative or no answer: shown.
        for r in ["Accepted", "Tentative", "None"] {
            assert!(!declined_meeting_hidden(Some(r), 0, 0), "{r}");
        }
        assert!(!declined_meeting_hidden(None, 0, 0));
        // The chat's own unhide time and the sync's RSVP, each on its own:
        // unhidden in Teams after the kept sync, the chat stays shown.
        let (r, u) = super::merge_rsvp(None, Some(500), Some(("Declined".into(), 0)));
        assert_eq!((r.as_deref(), u), (Some("Declined"), 500));
        assert!(!declined_meeting_hidden(r.as_deref(), u, 0));
        // The later unhide time wins either way; the chat's own RSVP first.
        assert_eq!(
            super::merge_rsvp(
                Some("Accepted".into()),
                Some(5),
                Some(("Declined".into(), 9))
            ),
            (Some("Accepted".into()), 9)
        );
        assert_eq!(super::merge_rsvp(None, None, None), (None, 0));
    }

    #[test]
    fn hidden_chats_stay_hidden_until_something_newer() {
        assert!(hidden_until_newer(Some(1794226106734), Some(1794177028993)));
        assert!(!hidden_until_newer(
            Some(1794226106734),
            Some(1794226200000)
        ));
        assert!(hidden_until_newer(Some(5), None));
        assert!(!hidden_until_newer(None, Some(1)));
        assert!(!hidden_until_newer(Some(0), Some(1)));
    }

    #[test]
    fn new_thread_ids_come_from_location_or_body() {
        assert_eq!(
            thread_id_from_reply(Some("https://x/v1/threads/19:abc@thread.v2"), "").as_deref(),
            Some("19:abc@thread.v2")
        );
        assert_eq!(
            thread_id_from_reply(None, r#"{"id":"19:def@thread.v2"}"#).as_deref(),
            Some("19:def@thread.v2")
        );
        assert_eq!(
            thread_id_from_reply(Some("https://x/v1/threads/evil"), "{}"),
            None
        );
    }
}

/// Send a message using an existing client (shared helper).
pub async fn send_message_with_client(
    client: &TeamsClient,
    chat_id: &str,
    message: &str,
) -> Result<()> {
    // (Teams' answer to a send in a meeting chat: its time taken now, its
    // writes once the message has gone, never in its way; TASK-0894.)
    let wake = super::meeting_wake::SendWake::before(chat_id);
    let base = client.chat_service_url();
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages",
        base,
        super::path_segment(chat_id)
    );

    // (Its lines as the desktop sends them: one paragraph, a <br> for
    // each line break.)
    let mut body = serde_json::json!({
        "content": super::outbox::plain_html(message),
        "messagetype": "RichText/Html",
        "contenttype": "text"
    });
    // Teams clients send the sender's display name with every message; the
    // service stores it as-is, and clients that do not look the sender up
    // themselves show a blank name without it.
    if let Some(name) = client.display_name() {
        body["imdisplayname"] = serde_json::Value::String(name);
    }

    tracing::debug!("Sending message to {}", url);
    let sent = client.chat_post(&url, &body).await;
    if let Some(w) = wake {
        w.start(client);
    }
    sent?;
    Ok(())
}

/// Send a formatted message: `html` is what the compose editor produced
/// (converted to Teams' safe HTML here).
pub async fn send_html_with_client(
    client: &TeamsClient,
    chat_id: &str,
    editor_html: &str,
) -> Result<()> {
    let html = super::messages::teams_html_from_editor(editor_html);
    if html.trim().is_empty() {
        return Ok(());
    }
    // (Teams' answer to a send in a meeting chat: its time taken now, its
    // writes once the message has gone, never in its way; TASK-0894.)
    let wake = super::meeting_wake::SendWake::before(chat_id);
    let base = client.chat_service_url();
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages",
        base,
        super::path_segment(chat_id)
    );
    let mut body = serde_json::json!({
        "content": html,
        "messagetype": "RichText/Html",
        "contenttype": "text"
    });
    if let Some(name) = client.display_name() {
        body["imdisplayname"] = serde_json::Value::String(name);
    }
    let sent = client.chat_post(&url, &body).await;
    if let Some(w) = wake {
        w.start(client);
    }
    sent?;
    Ok(())
}

/// The body Teams posts for "typing" (`Control/Typing`).
fn typing_body() -> serde_json::Value {
    serde_json::json!({
        "content": "",
        "contenttype": "Application/Message",
        "messagetype": "Control/Typing",
    })
}

/// Tell the chat's other members you are typing (Teams clients send this
/// every few seconds while the compose box changes).
pub async fn send_typing(client: &TeamsClient, chat_id: &str) -> Result<()> {
    let base = client.chat_service_url();
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages",
        base,
        super::path_segment(chat_id)
    );
    // Teams' body exactly (sendTypingIndicator, worker inner_c `DP`;
    // TASK-0616): no display name, contenttype "Application/Message".
    let body = typing_body();
    client.chat_post(&url, &body).await?;
    Ok(())
}

/// Teams' Block / Unblock bot conversation: the bot's 1:1 chat gets the
/// thread property `messagingdisabled` "true" / "false" (`PUT
/// /v1/threads/{id}/properties?name=messagingdisabled`).
pub async fn set_messaging_disabled(
    client: &TeamsClient,
    chat_id: &str,
    disabled: bool,
) -> Result<()> {
    anyhow::ensure!(
        chat_id.starts_with("19:") && chat_id.len() < 300,
        "Not a chat"
    );
    let url = format!(
        "{}/v1/threads/{}/properties?name=messagingdisabled",
        client.chat_service_url(),
        super::tabs::encode_uri_component(chat_id)
    );
    client
        .chat_request(
            reqwest::Method::PUT,
            &url,
            &serde_json::json!({ "messagingdisabled": disabled.to_string() }),
        )
        .await
        .context("Block bot conversation")?;
    Ok(())
}

/// A bot's 1:1 chat with you and whether you blocked it: Teams keeps the
/// block on the thread (`messagingdisabled`), which the conversations list
/// leaves out, so the thread itself is read (`GET /v1/threads/{id}`).
pub async fn bot_chat(client: &TeamsClient, bot_id: &str) -> Option<(String, bool)> {
    let me = client.object_id()?.to_ascii_lowercase();
    let bot = bot_id.trim_start_matches("28:").to_ascii_lowercase();
    if bot.is_empty() || bot.len() > 64 {
        return None;
    }
    let ids = [
        format!("19:{me}_{bot}@unq.gbl.spaces"),
        format!("19:{bot}_{me}@unq.gbl.spaces"),
    ];
    // (Once the chat list was read, it says which of the two exists, and
    // a bot with no chat listed has none: a fresh account read both ids of
    // every bot in its app bar, each answered 404; TASK-0893. The block
    // itself is read from that chat's thread alone.)
    let ids: Vec<String> = if listed(client, &ids[0]).is_some() {
        ids.into_iter()
            .filter(|id| listed(client, id).flatten().is_some())
            .collect()
    } else {
        ids.into()
    };
    for id in ids {
        let url = format!(
            "{}/v1/threads/{}?view=msnp24Equivalent",
            client.chat_service_url(),
            super::tabs::encode_uri_component(&id)
        );
        let Ok(r) = client.chat_get(&url).await else {
            continue;
        };
        let Ok(v) = r.json::<serde_json::Value>().await else {
            continue;
        };
        if v.get("id").is_none() {
            continue;
        }
        let blocked = v
            .pointer("/properties/messagingdisabled")
            .or_else(|| v.pointer("/threadProperties/messagingdisabled"))
            .and_then(|b| b.as_str())
            == Some("true");
        return Some((id, blocked));
    }
    None
}

// ---------------------------------------------------------------------------
// Data-returning API functions for TUI integration
// ---------------------------------------------------------------------------

/// Chat metadata for TUI display.
#[allow(dead_code)]
#[derive(Default)]
pub struct ChatInfo {
    pub id: String,
    pub name: String,
    /// A direct chat still missing both a directory name and a peer byline.
    pub name_unresolved: bool,
    pub is_group: bool,
    pub last_message_time: Option<String>,
    pub last_message_sender: Option<String>,
    pub last_message_preview: Option<String>,
    /// The preview is Teams' own words for a system event or media
    /// ("Bot added", "Sent an image"), shown in italics.
    pub last_message_system: bool,
    /// The call going on in this chat.
    pub live_call: Option<LiveCall>,
    /// You muted it.
    pub muted: bool,
    /// Its mute is by your meeting-chat notification settings (a meeting
    /// chat whose alerts say nothing): who made it and your RSVP, for the
    /// mute to follow your settings (TASK-0924).
    pub settings_mute: Option<SettingsMute>,
    /// Nothing has been said in it yet (`isemptyconversation`).
    pub empty: bool,
    /// Teams' chat list leaves it out (an empty one-on-one, a lobby or
    /// breakout room chat, a meeting chat you left; see `unlisted`).
    pub unlisted: bool,
    /// Teams' chat list leaves it out for having no last message, until one
    /// comes or you open it (`no_last_message`; TASK-0890).
    pub no_last_message: bool,
    /// A meeting chat's RSVP mode as Teams would have it ([`rsvp_mode`]),
    /// for what decides its mute again later (TASK-0911).
    pub rsvp_mode: RsvpMode,
    /// When it last saw activity, for Teams' Most recent order: its last
    /// message, or when you joined it (an empty chat), whichever is later
    /// (Unix milliseconds).
    pub activity_ms: i64,
    /// You hid it and nothing newer has been said (Teams' Hide sets
    /// `historyHiddenTime`; a newer message shows the chat again).
    pub hidden: bool,
    /// You created it (meeting chats: the creator can't leave).
    pub is_creator: bool,
    /// The org's retention policy has deleted messages before this time
    /// (threadProperties.retentionHorizonV2, ms; 0 for none): Teams then
    /// tops the fully loaded chat with "We've deleted older messages due to
    /// your org's retention policy." (212529 `an`, TASK-0614).
    pub retention_ms: i64,
    /// You hid the chat at this time (the conversation property
    /// `historyHiddenTime`, ms; 0 for none): Teams keeps the messages up to
    /// then out of its timeline, under "Show hidden chat history"
    /// (ThreadActivity/ShowChatHistory; TASK-0616).
    pub history_hidden_ms: i64,
    /// A meeting's group chat for its organizers and helpers (Teams'
    /// `meetingChatType` "Backroom"): "event" for a town hall's or a
    /// webinar's (Teams' "Event group"), "meeting" for a meeting's
    /// ("Planning group"), else "".
    pub backroom: String,
    /// A backroom chat's own title (its name without Teams' prefix).
    pub topic: String,
    /// A group chat with a name of its own (its thread's topic), not one
    /// named after its members.
    pub named: bool,
    /// Where you last read it (its consumption horizon's arrival time, ms;
    /// 0 never): Teams' go-to ranking weighs how recently you read a chat.
    pub horizon_ms: i64,
    /// When it was made (threadProperties.createdat, ms).
    pub created_ms: i64,
    /// A group chat's members as Teams names a chat after them (its
    /// chatTitle.shortTitle; go-to shows it under a named chat's topic),
    /// and its roster title's names (Teams' chatTitle.longTitle: every
    /// member's full name, you included, in name order; a meeting chat's
    /// from the chat sync's members; go-to matches a chat's members on it).
    pub member_title: String,
    pub member_names: Vec<String>,
    /// How many members `member_names` was read from (a group chat's or a
    /// meeting chat's roster; 0 for other chats). Fewer names than this:
    /// some members' profiles aren't known (their names are left out).
    pub member_count: usize,
    /// A group chat with nobody in it but you.
    pub alone: bool,
    /// You left it (Teams' go-to leaves those out but lists the meeting
    /// chats its chat list doesn't).
    pub left: bool,
    /// A bot's 1:1 chat you blocked (Teams' Block bot conversation sets
    /// the thread's `messagingdisabled` to "true").
    pub messaging_disabled: bool,
    /// The thread is disabled (threadProperties.isDisabled) or write-locked
    /// (the conversation's `isThreadReadOnly`): Teams shows no call control
    /// then (944031 `jn`, TASK-0613).
    pub disabled: bool,
    pub read_only: bool,
    /// A one-on-one chat with a bot (`19:{you}_{bot}@unq.gbl.spaces`, the
    /// bot showing as `28:{its id}` as the last message's sender or as who
    /// added you): Teams' chat list keeps it, its quick-start dialog doesn't
    /// (worker 3398 `LN`).
    pub bot: bool,
    /// The thread's `cfet` is "true" (a chat of external access, as one
    /// that once held someone on Teams free): Teams' quick-start dialog
    /// offers no app there (shared worker 40799 `we`, with
    /// enableExternalChatAppAccess).
    pub cfet: bool,
    /// Unread as Teams counts it: someone else's message newer than your
    /// read horizon, or marked unread (see `messages::is_unread`).
    pub unread: bool,
    /// A chat request you haven't answered (see `is_chat_request`): Teams
    /// shows "… wants to chat with you" with Block and Accept.
    pub request: bool,
    /// Who asked, for a request: the person who added you (`addedBy`),
    /// and their name as the chat names read it. Teams free's Requests
    /// list shows a request under that person's name, a group's too.
    pub inviter: Option<String>,
    pub inviter_name: Option<String>,
    /// A one-on-one chat's other person, when its id doesn't name them
    /// (a `19:uni01_…@thread.v2` chat with a Teams free user).
    pub peer: Option<String>,
    /// Someone in it uses Teams free (an `8:live:` member): Teams shows
    /// them as External and turns off calls and files in the chat.
    pub external: bool,
    /// A one-on-one chat with a phone number (an SMS chat, see
    /// [`is_sms_chat`]): Teams tags its row "(SMS)" where others get
    /// "(External)".
    pub sms: bool,
}

/// Whether a work account's chat is an SMS chat, as Teams 26334 tells
/// (isTFWSmsChat, module 417750 lC): a one-on-one chat with no one on
/// Teams free in it and a phone number (`4:`) among its members. Its row
/// shows Teams' "(SMS)" (sms_external_tag_with_brackets) after the
/// preview, in place of "(External)".
pub fn is_sms_chat(one_on_one: bool, personal: bool, members: &[String]) -> bool {
    !personal
        && one_on_one
        && !members.iter().any(|m| crate::identity::is_consumer_mri(m))
        && members.iter().any(|m| m.starts_with("4:"))
}

/// Teams' backroom chat kind from the thread's properties (its
/// `meetingChatType` and the meeting's template, the chat's `isTownhall`
/// / `isWebinar`).
pub fn backroom_kind(
    thread: &std::collections::HashMap<String, serde_json::Value>,
) -> &'static str {
    let backroom = thread
        .get("meetingChatType")
        .and_then(|v| v.as_str())
        .is_some_and(|t| t.eq_ignore_ascii_case("backroom"));
    if !backroom {
        return "";
    }
    let meeting: serde_json::Value = match thread.get("meeting") {
        Some(serde_json::Value::String(s)) => serde_json::from_str(s).unwrap_or_default(),
        Some(v) => v.clone(),
        None => serde_json::Value::Null,
    };
    let template = ["/templateDetails/id", "/templateDetails/templateId"]
        .iter()
        .find_map(|p| meeting.pointer(p).and_then(|v| v.as_str()))
        .unwrap_or_default()
        .to_lowercase();
    if template == crate::calling::live_event::TOWNHALL_TEMPLATE
        || template == crate::calling::live_event::WEBINAR_TEMPLATE
    {
        "event"
    } else {
        "meeting"
    }
}

/// The chats the chat list last read: chat id → its topic ("" unnamed).
/// Activity names a chat's place from it, as Teams does from its own
/// store, rather than reading the thread (TASK-0728).
static LISTED_TOPICS: std::sync::RwLock<Option<std::collections::HashMap<String, String>>> =
    std::sync::RwLock::new(None);

/// A chat's topic as the chat list last read it ("" unnamed); `None`
/// when the list hasn't had the chat.
pub fn listed_chat_topic(chat_id: &str) -> Option<String> {
    LISTED_TOPICS.read().ok()?.as_ref()?.get(chat_id).cloned()
}

/// Remember the chats a list read (each list adds to what's kept).
pub fn remember_listed_topics(topics: impl IntoIterator<Item = (String, String)>) {
    if let Ok(mut m) = LISTED_TOPICS.write() {
        m.get_or_insert_with(Default::default).extend(topics);
    }
}

/// The backroom chats seen in the chat list: chat id → (kind, title).
static BACKROOMS: std::sync::RwLock<Option<std::collections::HashMap<String, (String, String)>>> =
    std::sync::RwLock::new(None);

/// A chat's backroom kind and own title, if the chat list said it is one.
pub fn backroom_of(chat_id: &str) -> Option<(String, String)> {
    BACKROOMS.read().ok()?.as_ref()?.get(chat_id).cloned()
}

/// A backroom chat's title as Teams shows it: "Event group: {title}"
/// (event_backroom_chat_title_prefix) or "Planning group: {title}"
/// (meeting_backroom_chat_title_prefix), in the app language.
pub fn backroom_title(kind: &str, title: &str) -> String {
    match kind {
        "event" => crate::i18n::fill(
            &crate::i18n::tr_id("Event group: %1", "messaging:k6wwmex4q"),
            &[title],
        ),
        "meeting" => crate::i18n::fill(
            &crate::i18n::tr_id("Planning group: %1", "messaging:k21d43hht"),
            &[title],
        ),
        _ => title.to_string(),
    }
}

/// Your notes-to-self chat's name, as Teams lists it: "{you} (You)"
/// (chat_self_chat_header_title, in the app language).
pub fn notes_name(my_name: &str) -> String {
    crate::i18n::fill(
        &crate::i18n::tr_id("%1 (You)", "messaging:kdq26mx1z"),
        &[my_name],
    )
}

/// The chats as Teams lists them: your notes-to-self chat (48:notes) first
/// as "{you} (You)", then the rest. System streams (48:drafts, 48:threads,
/// call logs, notifications, mentions…) aren't chats, channels belong under
/// their team, and chats Teams leaves out (`unlisted`) or you hid aren't
/// listed. Chats nothing has been said in are listed, as Teams does.
pub fn listed_chats(chats: Vec<ChatInfo>, my_name: &str) -> Vec<ChatInfo> {
    let mut notes = None;
    let mut rest = Vec::new();
    for mut c in chats {
        if c.id == "48:notes" {
            c.name = notes_name(my_name);
            notes = Some(c);
        } else if !c.id.starts_with("48:")
            && !c.id.ends_with("@thread.tacv2")
            && !c.id.ends_with("@thread.skype")
            && !c.unlisted
            && !c.hidden
        {
            rest.push(c);
        }
    }
    notes.into_iter().chain(rest).collect()
}

/// Whether a meeting chat stays out of the list because you declined the
/// meeting, as Teams 26334.1703 has it (its hidden check in the v1 and v2
/// RSVP modes; OST can't see Teams' ECS mode, and these are what Teams
/// shows for OST Test 2): the RSVP is "Declined" and the chat's
/// `lastMeetingUnhideTime` isn't later than its history-hidden time. A
/// message someone else posts after you declined doesn't bring it back,
/// in Teams either: only the unhide time does, which Teams sets when you
/// send in the chat, unmute it or join the meeting (TASK-0890).
pub fn declined_meeting_hidden(rsvp: Option<&str>, unhide_ms: i64, history_hidden_ms: i64) -> bool {
    rsvp == Some("Declined") && history_hidden_ms >= unhide_ms
}

/// [`declined_meeting_hidden`] in a chat's RSVP mode: Teams' hidden check
/// applies it in v1 and v2 only (module 216480's lb); in v2Declined a
/// declined meeting's chat is listed, muted by its own switch, and legacy
/// has no RSVP rule (TASK-0911).
pub fn declined_meeting_hidden_in(
    mode: RsvpMode,
    rsvp: Option<&str>,
    unhide_ms: i64,
    history_hidden_ms: i64,
) -> bool {
    matches!(mode, RsvpMode::V1 | RsvpMode::V2)
        && declined_meeting_hidden(rsvp, unhide_ms, history_hidden_ms)
}

/// The RSVP flags the last chat list read was decided with.
static RSVP_USED: std::sync::Mutex<Option<RsvpSettings>> = std::sync::Mutex::new(None);

/// Whether the RSVP flags differ from those the last chat list read used
/// (ECS loaded after it, on a fresh start: Codex on #823), so its rows'
/// mute and declined state want reading again.
pub fn rsvp_settings_changed_since_list() -> bool {
    let used = *RSVP_USED.lock().unwrap_or_else(|e| e.into_inner());
    rsvp_settings_changed(used, rsvp_settings())
}

/// Whether a list decided with `used` (None: no list read yet, nothing to
/// redo) wants reading again under `now`.
fn rsvp_settings_changed(used: Option<RsvpSettings>, now: RsvpSettings) -> bool {
    used.is_some_and(|used| used != now)
}

/// Logs the RSVP flags and the mode a chat with a message now would have,
/// once a sign-in, so live checks can see which mode OST chose (TASK-0911).
fn log_rsvp_mode_once(client: &TeamsClient, s: &RsvpSettings) {
    static DONE: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);
    let session = client.session();
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if *done == Some(session) {
        return;
    }
    *done = Some(session);
    let from_ecs = |ns: &str, key: &str| super::ecs::setting(ns, key).map(|v| v.to_string());
    tracing::info!(
        v2 = ?from_ecs("meetingConversation", "enableMeetingChatNotificationRSVPv2"),
        v2_declined = ?from_ecs("meetingConversation", "enableMeetingChatNotificationRSVPv2Declined"),
        threshold = ?from_ecs("meetingConversation", "rsvpV2MessageTimeThreshold"),
        rsvp_based = ?from_ecs("chat", "enableRSVPBasedMeetingChatNotifications"),
        ecs_loaded = super::ecs::loaded(),
        "RSVP-MODE {:?} for a chat with a message now ({s:?}; ECS's own values beside, None where it sets none)",
        rsvp_mode(s, Some(crate::clock::now_ms()))
    );
}

/// A meeting chat's RSVP and unhide time from its own properties
/// (`meetingInfo`'s `rsvpStatus`, `lastMeetingUnhideTime`), else from the
/// CSA sync, which Teams takes them from (`userMeetingInfo`).
fn meeting_rsvp(
    id: &str,
    properties: Option<&std::collections::HashMap<String, serde_json::Value>>,
) -> (Option<String>, i64) {
    let rsvp = properties
        .and_then(|p| p.get("meetingInfo"))
        .and_then(|m| match m {
            serde_json::Value::String(s) => serde_json::from_str::<serde_json::Value>(s).ok(),
            v => Some(v.clone()),
        })
        .and_then(|m| m["rsvpStatus"].as_str().map(str::to_string));
    let unhide = properties
        .and_then(|p| p.get("lastMeetingUnhideTime"))
        .map(super::chat_sync::time_ms);
    merge_rsvp(rsvp, unhide, super::chat_sync::meeting_rsvp(id))
}

/// A meeting chat's RSVP and unhide time from its own properties (`rsvp`,
/// `unhide`) and the kept sync's (`synced`), each on its own: the RSVP the
/// chat's own, else the sync's; the unhide time the later of the two (it
/// only moves forward, and a sync kept from before you unhid the chat in
/// Teams mustn't keep it hidden: Codex on #767).
fn merge_rsvp(
    rsvp: Option<String>,
    unhide: Option<i64>,
    synced: Option<(String, i64)>,
) -> (Option<String>, i64) {
    let (synced_rsvp, synced_unhide) = synced.map_or((None, 0), |(r, u)| (Some(r), u));
    (rsvp.or(synced_rsvp), unhide.unwrap_or(0).max(synced_unhide))
}

/// Whether a chat you hid stays hidden: hidden at `hidden_ms` and its last
/// message (`last_ms`) isn't newer.
pub fn hidden_until_newer(hidden_ms: Option<i64>, last_ms: Option<i64>) -> bool {
    match hidden_ms {
        Some(h) if h > 0 => last_ms.is_none_or(|l| l <= h),
        _ => false,
    }
}

/// A single message for TUI display.
#[derive(Default)]
pub struct MessageInfo {
    pub sender: String,
    pub timestamp: String,
    pub content: String,
    /// A channel post's subject (Teams' "Add a subject"), or "".
    pub subject: String,
    /// Its formatting: the sanitized HTML and flow parts (quotes, code
    /// blocks, pictures), and its files' names; empty for text-only rows
    /// (events, recordings).
    pub html: String,
    pub flow: Vec<super::messages::FlowPart>,
    pub files: Vec<String>,
}

/// List recent chats and return structured data.
/// The chat list's older slices (its first page's backward links), as last
/// read for an account: kept for the process, and on disk with the profile
/// for its next start (`chat-older.json`, owner-only; TASK-0908).
#[derive(serde::Serialize, serde::Deserialize)]
struct Older {
    /// Whose list (the account's MRI).
    mri: String,
    /// When the slices were read (seconds since the epoch).
    read_at: u64,
    conversations: Vec<serde_json::Value>,
    /// How many slices.
    pages: usize,
    /// Whether every slice was read (the slices' cap not reached).
    whole: bool,
    /// The sign-in session they were read or loaded in (not kept on disk):
    /// a sign-in that ended, even without a sign-out, and began again
    /// takes them from disk again, where the kept-aside rule applies (Codex
    /// on #814).
    #[serde(skip)]
    session: u64,
}

impl Older {
    fn age(&self) -> std::time::Duration {
        std::time::Duration::from_secs(unix_now().saturating_sub(self.read_at))
    }
}

static OLDER: std::sync::Mutex<Option<Older>> = std::sync::Mutex::new(None);

/// How long kept older slices stand before they're read again (in a run,
/// and from one start to the next).
const KEPT_OLDER_FOR: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

fn kept_older_path() -> Option<std::path::PathBuf> {
    kept_names_path().and_then(|p| p.parent().map(|d| d.join("chat-older.json")))
}

/// The older slices kept on disk for `me`, if they're `me`'s.
fn load_kept_older(me: &str) -> Option<Older> {
    let path = kept_older_path()?;
    let kept: Older = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    (!me.is_empty() && kept.mri.eq_ignore_ascii_case(me)).then_some(kept)
}

fn save_kept_older(o: &Older) {
    let Some(path) = kept_older_path() else {
        return;
    };
    match serde_json::to_vec(o) {
        Ok(bytes) => {
            if let Err(e) = crate::private_fs::write_private(&path, &bytes) {
                tracing::debug!("older chat list slices not kept: {e}");
            }
        }
        Err(e) => tracing::debug!("older chat list slices not kept: {e}"),
    }
}

/// A new start, for tests: what this run kept of the older slices goes
/// (what's on disk stays).
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
pub(crate) fn forget_older_in_run() {
    *OLDER.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub async fn list_chats_data(client: &TeamsClient, limit: usize) -> Result<Vec<ChatInfo>> {
    // Strategy 1: CSA AFD endpoint with Bearer auth
    let csa_url = format!(
        "https://teams.microsoft.com/api/csa/api/v1/teams/users/ME/conversations?view=mychats&pageSize={}",
        limit
    );
    tracing::debug!("Trying CSA endpoint: {}", csa_url);
    // A personal account's chats are on Teams free's chat service (its
    // front door); the work CSA and aggregator don't know the account.
    let first = if client.is_personal() {
        let url = format!(
            "{}/v1/users/ME/conversations?view=mychats&pageSize={}",
            client.chat_service_url(),
            limit
        );
        Ok(client.chat_get(&url).await?)
    } else {
        client.csa_get(&csa_url).await
    };
    let resp = match first {
        Ok(r) => r,
        Err(e) => {
            tracing::debug!("CSA endpoint failed: {:#}, trying chatsvcagg", e);
            // Strategy 2: chatsvcagg with skypetoken auth
            let base = client.chatsvcagg_url();
            let url = format!(
                "{}/api/v2/users/ME/conversations?view=mychats&pageSize={}",
                base, limit
            );
            tracing::debug!("Trying chatsvcagg: {}", url);
            match client.chat_get(&url).await {
                Ok(r) => r,
                Err(e2) => {
                    tracing::debug!("chatsvcagg failed: {:#}, trying chat service", e2);
                    // Strategy 3: chat service (amer.ng.msg) with skypetoken auth
                    let base = client.chat_service_url();
                    let url = format!(
                        "{}/v1/users/ME/conversations?view=mychats&pageSize={}",
                        base, limit
                    );
                    client.chat_get(&url).await?
                }
            }
        }
    };

    let mut raw: serde_json::Value = resp
        .json()
        .await
        .context("Failed to parse conversations response")?;
    // The chat service hands the list out in time slices: the first page
    // holds the chats active lately, its backwardLink the older ones (in
    // ost-test1's case "OST empty chat test" and "OST large chat test",
    // which Teams' chat list shows from its full sync). Read them all.
    // (Older slices change only when a chat in them changes, and then it is
    // on the first page too: they're kept for ten minutes, each kept chat
    // brought up to date from the first page as it's read.)
    // (Kept in place and brought up to date there; only the chats the
    // first page doesn't hold are copied into the list.)
    // (With whether they were all of them, the slices' cap not reached:
    // Codex on #764.)
    // (Kept on disk with the profile for the next start too, the account
    // named, and brought up to date from each first page as in a run:
    // TASK-0849's warm start read 9 older slices again. TASK-0908's
    // experiment: a chat that changed while OST was closed, even one only
    // its reader changed (a hide), is in the first page with a new version.
    // Read again after KEPT_OLDER_FOR, which also drops chats gone since.)
    // (Only this sign-in's: they're taken, kept and saved through the
    // session the client was made in, so a sign-out meanwhile leaves none
    // behind, in this run or on disk, and a sign-in that ended (its refresh
    // token refused) and began again doesn't use this run's: Codex on #814.)
    let me = client.self_mri().unwrap_or_default();
    let session = client.session();
    let mine = |o: &Older| o.session == session && o.mri.eq_ignore_ascii_case(&me);
    let mut kept_whole = None;
    crate::auth::save_in_session(session, || {
        let mut kept = OLDER.lock().unwrap_or_else(|e| e.into_inner());
        if !kept.as_ref().is_some_and(mine) {
            *kept = load_kept_older(&me).map(|o| Older { session, ..o });
        }
        kept_whole = kept
            .as_ref()
            .filter(|o| o.age() < KEPT_OLDER_FOR)
            .map(|o| o.whole);
    });
    let fresh = kept_whole.is_some();
    // A slice that failed isn't kept: this list shows what was read, and
    // the next load reads them all again.
    let mut failed = false;
    // (Whether every slice was read: what the list leaves out is known not
    // to exist only then; TASK-0893's bot chats, Codex on #764.)
    let mut whole_list = kept_whole.unwrap_or(true);
    let mut unkept = None;
    if !fresh {
        let mut back = raw
            .pointer("/_metadata/backwardLink")
            .and_then(|l| l.as_str())
            .unwrap_or_default()
            .to_string();
        let (mut older, mut pages) = (Vec::new(), 0usize);
        while !back.is_empty() && pages < 20 {
            let url = if back.contains("pageSize=") {
                back.clone()
            } else {
                format!("{back}&pageSize=200")
            };
            let Ok(r) = client.chat_get(&url).await else {
                failed = true;
                break;
            };
            let Ok(mut more) = r.json::<serde_json::Value>().await else {
                failed = true;
                break;
            };
            pages += 1;
            let page = more
                .get_mut("conversations")
                .and_then(|c| c.as_array_mut())
                .map(std::mem::take)
                .unwrap_or_default();
            if page.is_empty() {
                back.clear();
                break;
            }
            older.extend(page);
            back = more
                .pointer("/_metadata/backwardLink")
                .and_then(|l| l.as_str())
                .unwrap_or_default()
                .to_string();
        }
        whole_list = !failed && back.is_empty();
        let mut read = Some(Older {
            mri: me.clone(),
            read_at: unix_now(),
            conversations: older,
            pages,
            whole: whole_list,
            session,
        });
        // (Not kept when a slice failed, nor once this sign-in ended: then
        // they make this list only.)
        if !failed {
            crate::auth::save_in_session(session, || {
                *OLDER.lock().unwrap_or_else(|e| e.into_inner()) = read.take();
            });
        }
        unkept = read;
    }
    let first: &[serde_json::Value] = raw
        .get("conversations")
        .and_then(|c| c.as_array())
        .map(Vec::as_slice)
        .unwrap_or_default();
    // Each kept chat brought up to date from the first page; the ones it
    // doesn't hold copied into the list.
    let with = |o: &mut Older| {
        let changed = refresh_older(&mut o.conversations, first);
        let mut seen: std::collections::HashSet<&str> = first
            .iter()
            .filter_map(|c| c.get("id").and_then(|i| i.as_str()))
            .collect();
        let extra: Vec<serde_json::Value> = o
            .conversations
            .iter()
            .filter(|c| {
                c.get("id")
                    .and_then(|i| i.as_str())
                    .is_some_and(|i| seen.insert(i))
            })
            .cloned()
            .collect();
        (changed, extra, o.pages)
    };
    let (changed, extra, pages) = match unkept.as_mut() {
        Some(o) => with(o),
        None => {
            let mut kept = OLDER.lock().unwrap_or_else(|e| e.into_inner());
            match kept.as_mut().filter(|o| mine(o)) {
                Some(o) => with(o),
                None => (false, Vec::new(), 0),
            }
        }
    };
    // (Kept on disk when read, and when a first page changed one; not a
    // slice that failed; only while this sign-in holds.)
    if unkept.is_none() && (changed || !fresh) {
        crate::auth::save_in_session(session, || {
            let kept = OLDER.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(o) = kept.as_ref().filter(|o| mine(o)) {
                save_kept_older(o);
            }
        });
    }
    if failed {
        *OLDER.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    if let Some(list) = raw.get_mut("conversations").and_then(|c| c.as_array_mut()) {
        list.extend(extra);
    }
    let body = ConversationsResponse::deserialize(&raw)
        .context("Failed to parse conversations response")?;

    let conversations = body.conversations.unwrap_or_default();
    // The same conversations as JSON, for the unread rule.
    let raw_convs: &[serde_json::Value] = raw
        .get("conversations")
        .and_then(|c| c.as_array())
        .map(Vec::as_slice)
        .unwrap_or_default();

    let own_oid = client.object_id();
    let me = client.self_mri().unwrap_or_default();
    let personal = client.is_personal();
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    // 1:1 chats' other people's names, from what's known, the rest in
    // batches (not one request per chat on every reload).
    let peer_mris: Vec<String> = conversations
        .iter()
        .filter(|c| !has_topic(c))
        .filter_map(|c| {
            let other = other_member_oid(c.id.as_deref()?, own_oid.as_deref()?)?;
            Some(format!("8:orgid:{}", other.to_ascii_lowercase()))
        })
        .collect();
    let peer_names = people_names(client, &peer_mris).await;
    // Meeting chats' backroom kinds, as Teams learns them: from its chat
    // sync (CSA), not from each meeting's thread (see `chat_sync`). Only
    // the titled ones whose properties don't say already.
    let meeting_ids: Vec<String> = conversations
        .iter()
        .filter(|c| {
            has_topic(c)
                && c.thread_properties
                    .as_ref()
                    .is_none_or(|p| backroom_kind(&p.extra).is_empty())
        })
        .filter_map(|c| c.id.clone())
        .filter(|id| id.starts_with("19:meeting_"))
        .collect();
    tracing::info!(
        conversations = conversations.len(),
        pages = pages + 1,
        titled_meetings = meeting_ids.len(),
        "chat list read"
    );
    // (A meeting chat whose roster changed since the sync listed its
    // members makes the next sync due.)
    super::chat_sync::note_meeting_rosters(
        &me,
        client.session(),
        conversations.iter().filter_map(|c| {
            let id = c.id.as_deref().filter(|id| id.starts_with("19:meeting_"))?;
            let p = c.thread_properties.as_ref()?;
            let v = p
                .extra
                .get("rosterVersion")
                .or_else(|| p.extra.get("version"))?;
            Some((id.to_string(), v.to_string()))
        }),
    );
    let backrooms = super::chat_sync::meeting_kinds(client, &meeting_ids).await;
    // Meeting chats' members as the chat sync listed them (Teams names a
    // meeting chat's roster from its sync, for up to 50 members), with
    // their profiles for the names.
    let meeting_members: std::collections::HashMap<String, Vec<String>> =
        super::chat_sync::synced_members(
            conversations
                .iter()
                .filter_map(|c| c.id.as_deref())
                .filter(|id| id.starts_with("19:meeting_")),
        )
        .into_iter()
        .filter(|(_, m)| !m.is_empty() && m.len() <= meeting_title_members_max())
        .collect();
    fetch_title_profiles(
        client,
        &meeting_members
            .values()
            .flatten()
            .cloned()
            .collect::<Vec<_>>(),
    )
    .await;
    // Each chat's roster version: a chat whose members changed since OST
    // last read them is read again when it's called.
    note_roster_versions(conversations.iter().filter_map(|c| {
        let id = c.id.as_deref()?;
        let p = c.thread_properties.as_ref()?;
        let v = p
            .extra
            .get("rosterVersion")
            .or_else(|| p.extra.get("version"))?;
        Some((id, v.to_string()))
    }));
    // Group chats without a name of their own are named after their
    // members, as Teams names them (never their thread id).
    let untitled: Vec<(String, String)> = conversations
        .iter()
        .filter(|c| !has_topic(c))
        .filter_map(|c| {
            let id = c.id.as_deref()?;
            let p = c.thread_properties.as_ref()?;
            let chat = p.extra.get("threadType").and_then(|t| t.as_str()) == Some("chat");
            (chat
                && id.starts_with("19:")
                && id.ends_with("@thread.v2")
                && !id.starts_with("19:meeting_"))
            .then(|| {
                let roster = p
                    .extra
                    .get("rosterVersion")
                    .or_else(|| p.extra.get("version"))
                    .map(|v| v.to_string())
                    .unwrap_or_default();
                (id.to_string(), roster)
            })
        })
        .collect();
    // Named group chats' member names too (Teams' go-to shows a named
    // chat's members under its topic and matches them).
    let named_groups: Vec<(String, String)> = conversations
        .iter()
        .filter(|c| has_topic(c))
        .filter_map(|c| {
            let id = c.id.as_deref()?;
            let p = c.thread_properties.as_ref()?;
            let chat = p.extra.get("threadType").and_then(|t| t.as_str()) == Some("chat");
            (chat
                && id.starts_with("19:")
                && id.ends_with("@thread.v2")
                && !id.starts_with("19:meeting_"))
            .then(|| {
                let roster = p
                    .extra
                    .get("rosterVersion")
                    .or_else(|| p.extra.get("version"))
                    .map(|v| v.to_string())
                    .unwrap_or_default();
                (id.to_string(), roster)
            })
        })
        .collect();
    let untitled_ids: std::collections::HashSet<&str> =
        untitled.iter().map(|(u, _)| u.as_str()).collect();
    let titles = generated_titles(client, &untitled, &named_groups, &me).await;
    let mut chats = Vec::new();
    // (Teams' RSVP flags, once for the read; each meeting chat's mode from
    // its last message's time: TASK-0911.)
    let rsvp_flags = rsvp_settings();
    *RSVP_USED.lock().unwrap_or_else(|e| e.into_inner()) = Some(rsvp_flags);
    log_rsvp_mode_once(client, &rsvp_flags);
    for (i, conv) in conversations.iter().enumerate() {
        let id = conv.id.as_deref().unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        // Teams free's call log stream is a system stream, not a chat.
        if is_system_stream(&id, conv.thread_properties.as_ref().map(|p| &p.extra)) {
            continue;
        }
        remember_listed_topics([(
            id.clone(),
            conv.thread_properties
                .as_ref()
                .and_then(|p| p.topic.clone())
                .unwrap_or_default(),
        )]);
        let unread = raw_convs
            .get(i)
            .is_some_and(|c| super::messages::is_unread(c, &me));
        // (The read position as this list knew it: a chat opens with it if
        // another device has read further since, TASK-0770.)
        if let Some(p) = raw_convs.get(i).and_then(|c| {
            super::messages::read_position(
                c.pointer("/properties/consumptionhorizon")
                    .and_then(|h| h.as_str()),
                c.pointer("/properties/consumptionHorizonBookmark")
                    .and_then(|h| h.as_str()),
            )
        }) {
            super::messages::remember_read_position(&id, p);
        }
        // OST_DEBUG_UNREAD=1: each chat's read state and what decided it
        // (TASK-0707: comparing OST's unread chats with Teams').
        if std::env::var_os("OST_DEBUG_UNREAD").is_some()
            && let Some(c) = raw_convs.get(i)
        {
            let last = c.get("lastMessage");
            let s = |v: Option<&serde_json::Value>| {
                v.and_then(|v| v.as_str()).unwrap_or_default().to_string()
            };
            tracing::info!(
                "UNREAD-DEBUG {} unread={} last.id={} type={} from={} compose={} horizon={:?} bookmark={:?}",
                id,
                unread,
                s(last.and_then(|l| l.get("id"))),
                s(last.and_then(|l| l.get("messagetype"))),
                s(last.and_then(|l| l.get("from")))
                    .rsplit('/')
                    .next()
                    .unwrap_or_default(),
                s(last.and_then(|l| l.get("composetime"))),
                s(c.pointer("/properties/consumptionhorizon")),
                s(c.pointer("/properties/consumptionHorizonBookmark")),
            );
        }

        let one_on_one_thread = conv
            .thread_properties
            .as_ref()
            .is_some_and(|p| is_one_on_one_thread(&p.extra));
        let is_group = (id.contains("thread") || id.contains("meeting")) && !one_on_one_thread;
        if one_on_one_thread {
            ONE_ON_ONE_THREADS
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .get_or_insert_with(Default::default)
                .insert(id.clone());
        }
        // Its members (when they were read for its name): its other person
        // and whether anyone in it is on Teams free.
        let members = known_title_members(&id);
        // (For a personal account, the people outside Teams free are
        // the work users.)
        let external = if personal {
            members
                .iter()
                .any(|m| crate::identity::work_object_id(m).is_some())
        } else {
            members.iter().any(|m| crate::identity::is_consumer_mri(m))
        };
        let sms = is_sms_chat(one_on_one_thread, personal, &members);
        let peer = one_on_one_thread
            .then(|| {
                members
                    .iter()
                    .find(|m| !m.eq_ignore_ascii_case(&me) && crate::identity::is_person_mri(m))
                    .cloned()
            })
            .flatten();
        let untitled_chat = untitled_ids.contains(id.as_str());
        let member_title = titles.get(&id).cloned().unwrap_or_default();
        let bot = bot_one_on_one(&id, conv);
        let peer_oid = own_oid.as_deref().and_then(|me| other_member_oid(&id, me));
        let mut name_unresolved = false;
        let mut name = if let Some(other) = peer_oid.filter(|_| !is_group && !has_topic(conv)) {
            let mri = format!("8:orgid:{}", other.to_ascii_lowercase());
            // A last message sent by you is not a name for the other person.
            let display = peer_names.get(&mri).cloned().or_else(|| {
                let sender = if bot { format!("28:{other}") } else { mri };
                raw_convs.get(i).and_then(|c| sender_name_if(c, &sender))
            });
            name_unresolved = display.is_none();
            display.unwrap_or_else(|| crate::i18n::tr_id("Unknown", "messaging:k7k6gmhup"))
        } else if untitled_chat {
            // (Its members unreadable: never the thread id.)
            // (A 1:1 with someone whose profile isn't yours to read yet,
            // such as a Teams free request: the name they sent with.)
            if member_title.is_empty() {
                one_on_one_thread
                    .then(|| raw_convs.get(i).and_then(|c| sender_name_unless(c, &me)))
                    .flatten()
                    .unwrap_or_else(|| crate::i18n::tr_id("Unknown", "messaging:k7k6gmhup"))
            } else {
                member_title.clone()
            }
        } else {
            conversation_name(conv)
        };
        // A 1:1 thread is named after the other person in full (the
        // generated names use given names, as a group's do).
        if one_on_one_thread
            && !has_topic(conv)
            && let Some(full) = peer.as_deref().and_then(known_person_name)
        {
            name = full;
            name_unresolved = false;
        }
        let mut backroom = conv
            .thread_properties
            .as_ref()
            .map(|p| backroom_kind(&p.extra))
            .unwrap_or_default()
            .to_string();
        if backroom.is_empty() && id.starts_with("19:meeting_") && has_topic(conv) {
            backroom = backrooms.get(&id).cloned().unwrap_or_default();
        }
        // (An event or planning group has no chat policy, yet is listed.)
        let is_backroom = !backroom.is_empty();
        let mut topic = String::new();
        if !backroom.is_empty() && has_topic(conv) {
            topic = name.clone();
            name = backroom_title(&backroom, &name);
            BACKROOMS
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .get_or_insert_with(Default::default)
                .insert(id.clone(), (backroom.clone(), topic.clone()));
        }
        let mut preview_system = false;
        let (last_time, last_sender, last_preview) = if let Some(ref msg) = conv.last_message {
            let time = msg
                .original_arrival_time
                .as_deref()
                .or(msg.compose_time.as_deref())
                .map(String::from);
            let sender = msg.im_display_name.clone();
            let (preview, system) = row_preview(
                msg.content.as_deref().unwrap_or_default(),
                msg.messagetype.as_deref().unwrap_or_default(),
                msg.properties.as_ref(),
            );
            preview_system = system;
            (time, sender, preview)
        } else {
            (None, None, None)
        };

        let named = has_topic(conv);
        let cfet = cfet_thread(&id)
            || conv
                .thread_properties
                .as_ref()
                .and_then(|p| p.extra.get("cfet"))
                .is_some_and(|v| {
                    v.as_bool().unwrap_or_else(|| {
                        v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("true"))
                    })
                });
        let thread_ms = |k: &str| {
            conv.thread_properties
                .as_ref()
                .and_then(|p| p.extra.get(k))
                .and_then(|j| {
                    j.as_str()
                        .and_then(|s| s.parse().ok())
                        .or_else(|| j.as_i64())
                })
                .unwrap_or(0)
        };
        let group_chat = is_group && !id.starts_with("19:meeting_") && id.ends_with("@thread.v2");
        let (member_names, member_count) = if group_chat {
            (title_member_names(&members), members.len())
        } else if let Some(m) = meeting_members.get(&id) {
            (title_member_names(m), m.len())
        } else {
            (Vec::new(), 0)
        };
        let alone = group_chat && members.len() == 1 && members[0].eq_ignore_ascii_case(&me);
        // (Teams' declined-meeting rule, from the chat's or the sync's
        // RSVP: TASK-0890.)
        let (rsvp, unhide) = meeting_rsvp(&id, conv.properties.as_ref());
        let history_hidden = conv
            .properties
            .as_ref()
            .and_then(|p| p.get("historyHiddenTime"))
            .map_or(0, super::chat_sync::time_ms);
        let rsvp_mode = rsvp_mode(
            &rsvp_flags,
            conv.last_message
                .as_ref()
                .and_then(|m| m.original_arrival_time.as_deref())
                .and_then(crate::clock::parse_instant)
                .map(crate::clock::millis),
        );
        let declined_hidden =
            declined_meeting_hidden_in(rsvp_mode, rsvp.as_deref(), unhide, history_hidden);
        // (Teams' list rule: a chat with no last message isn't listed,
        // TASK-0890.)
        let no_last = no_last_message(
            &id,
            conv.last_message.as_ref().is_some_and(|m| {
                m.content.as_deref().is_some_and(|c| !c.is_empty())
                    || m.original_arrival_time.is_some()
            }),
            super::quiet_chats::newest_of(client, &id).is_some(),
            opened_this_session(&id),
        );
        // (Teams' mute: the chat's alerts property, from the chat service's
        // list or else the sync's isMuted; for a meeting chat with neither,
        // Teams' default by who made it and your RSVP. TASK-0911.)
        let facts = super::chat_sync::meeting_facts(&id);
        let alerts = conv
            .properties
            .as_ref()
            .and_then(|p| p.get("alerts"))
            .and_then(|a| a.as_str());
        let creator = facts
            .as_ref()
            .map(|f| f.creator.as_str())
            .filter(|c| !c.is_empty())
            .or_else(|| {
                conv.thread_properties
                    .as_ref()
                    .and_then(|p| p.extra.get("creator"))
                    .and_then(|c| c.as_str())
            })
            .unwrap_or_default();
        // (The chat service's own isCreator says so too, where the sync
        // hasn't named the maker: Codex on #806.)
        let is_creator = conv
            .thread_properties
            .as_ref()
            .and_then(|p| p.extra.get("isCreator"))
            .and_then(|c| c.as_bool())
            .unwrap_or(false);
        let made_by_you = is_creator || (!creator.is_empty() && creator.eq_ignore_ascii_case(&me));
        let said = alerts_muted(alerts).or(facts.as_ref().and_then(|f| f.muted));
        let meeting = id.starts_with("19:meeting_");
        let muted = chat_muted(said, meeting, rsvp_mode, made_by_you, rsvp.as_deref());
        let settings_mute = (said.is_none() && meeting).then(|| SettingsMute {
            made_by_you,
            rsvp: rsvp.clone(),
        });
        // OST_DEBUG_UNREAD=1: a meeting chat's list decisions (TASK-0890's
        // live RSVP check; TASK-0911's mute).
        if id.contains("meeting_") && std::env::var_os("OST_DEBUG_UNREAD").is_some() {
            // (Teams takes a chat's hidden time from historyHiddenTime, else
            // unpinnedTime: module 141703's R6.)
            let unpinned = conv.properties.as_ref().and_then(|p| p.get("unpinnedTime"));
            let sync_muted = facts.as_ref().and_then(|f| f.muted);
            tracing::info!(
                "LIST-DEBUG {id} rsvp={rsvp:?} unhide={unhide} history_hidden={history_hidden} unpinned={unpinned:?} declined_hidden={declined_hidden} no_last={no_last} made_by_you={made_by_you} alerts={alerts:?} sync_muted={sync_muted:?} mode={rsvp_mode:?} muted={muted}"
            );
        }
        // (Hidden until something newer is said: Hide, or Remove chat
        // history.)
        let hidden_otherwise = hidden_until_newer(
            ["historyHiddenTime", "clearHistoryTime"]
                .iter()
                .filter_map(|k| {
                    conv.properties
                        .as_ref()
                        .and_then(|p| p.get(*k))
                        .and_then(|h| {
                            h.as_str()
                                .and_then(|s| s.parse().ok())
                                .or_else(|| h.as_i64())
                        })
                })
                .max(),
            conv.last_message
                .as_ref()
                .and_then(|m| m.original_arrival_time.as_deref())
                .and_then(crate::clock::parse_instant)
                .map(crate::clock::millis),
        );
        // A meeting chat as Teams' answers to sending, joining, a mention
        // and the menu's unmute read it (TASK-0894).
        if id.starts_with("19:meeting_") {
            super::meeting_wake::note(
                client.session(),
                &id,
                super::meeting_wake::ChatState {
                    alerts_set: alerts.is_some()
                        || facts.as_ref().is_some_and(|f| f.muted.is_some()),
                    rsvp: rsvp.clone(),
                    unhide_ms: unhide,
                    history_hidden_ms: history_hidden,
                    last_message_ms: conv
                        .last_message
                        .as_ref()
                        .and_then(|m| m.original_arrival_time.as_deref())
                        .and_then(crate::clock::parse_instant)
                        .map(crate::clock::millis),
                    live_chat: conv
                        .thread_properties
                        .as_ref()
                        .and_then(|p| p.extra.get("isLiveChatEnabled"))
                        .is_some_and(live_chat_on),
                    hidden_otherwise,
                },
            );
        }
        chats.push(ChatInfo {
            horizon_ms: conv
                .properties
                .as_ref()
                .and_then(|p| p.get("consumptionhorizon"))
                .and_then(|h| h.as_str())
                .map(horizon_arrival)
                .unwrap_or(0),
            created_ms: thread_ms("createdat"),
            member_title: if named && group_chat {
                member_title
            } else {
                String::new()
            },
            member_names,
            member_count,
            alone,
            left: conv
                .thread_properties
                .as_ref()
                .is_some_and(|p| left(&p.extra)),
            id,
            name,
            name_unresolved,
            is_group,
            named,
            last_message_time: last_time,
            last_message_sender: last_sender,
            last_message_preview: last_preview,
            last_message_system: preview_system,
            live_call: conv
                .thread_properties
                .as_ref()
                .and_then(|p| live_call(&p.extra, now_secs)),
            muted,
            settings_mute,
            messaging_disabled: conv
                .thread_properties
                .as_ref()
                .and_then(|p| p.extra.get("messagingdisabled"))
                .and_then(|v| v.as_str())
                .is_some_and(|v| v.eq_ignore_ascii_case("true")),
            disabled: conv
                .thread_properties
                .as_ref()
                .and_then(|p| p.extra.get("isDisabled"))
                .is_some_and(truthy_prop),
            read_only: conv
                .properties
                .as_ref()
                .and_then(|p| p.get("isThreadReadOnly"))
                .or_else(|| {
                    conv.thread_properties
                        .as_ref()
                        .and_then(|p| p.extra.get("isThreadReadOnly"))
                })
                .is_some_and(truthy_prop),
            bot,
            cfet,
            empty: conv
                .properties
                .as_ref()
                .and_then(|p| p.get("isemptyconversation"))
                .and_then(|e| e.as_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("true")),
            // Hidden (Hide) or its history removed (Remove chat history):
            // listed again once something newer is said.
            hidden: declined_hidden || hidden_otherwise,
            backroom,
            topic,
            is_creator,
            retention_ms: conv
                .thread_properties
                .as_ref()
                .and_then(|p| p.extra.get("retentionHorizonV2"))
                .map_or(0, retention_horizon),
            history_hidden_ms: conv
                .properties
                .as_ref()
                .and_then(|p| p.get("historyHiddenTime"))
                .map_or(0, retention_horizon),
            unread,
            request: raw_convs.get(i).is_some_and(is_chat_request),
            inviter: raw_convs
                .get(i)
                .filter(|c| is_chat_request(c))
                .and_then(|c| c["properties"]["addedBy"].as_str())
                .filter(|m| crate::identity::is_person_mri(m))
                .map(str::to_string),
            inviter_name: raw_convs
                .get(i)
                .filter(|c| is_chat_request(c))
                .and_then(|c| {
                    let by = c["properties"]["addedBy"].as_str()?;
                    known_person_name(by).or_else(|| sender_name_if(c, by))
                }),
            peer,
            external,
            sms,
            activity_ms: {
                let message = conv
                    .last_message
                    .as_ref()
                    .and_then(|m| m.original_arrival_time.as_deref())
                    .and_then(crate::clock::parse_instant)
                    .map(crate::clock::millis)
                    .unwrap_or(0);
                let joined = conv
                    .thread_properties
                    .as_ref()
                    .and_then(|p| p.extra.get("lastjoinat"))
                    .and_then(|j| {
                        j.as_str()
                            .and_then(|s| s.parse().ok())
                            .or_else(|| j.as_i64())
                    })
                    .unwrap_or(0);
                message.max(joined)
            },
            unlisted: conv.thread_properties.as_ref().is_some_and(|p| {
                let empty = conv
                    .properties
                    .as_ref()
                    .and_then(|p| p.get("isemptyconversation"))
                    .and_then(|e| e.as_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("true"));
                unlisted(&p.extra, empty, !is_group, is_backroom)
            }),
            no_last_message: no_last,
            rsvp_mode,
        });
    }

    // Teams' Most recent order (checked on winpc 2026-11-15: an empty Meet
    // now chat joined after a one-on-one's last message lists above it).
    chats.sort_by(|a, b| b.activity_ms.cmp(&a.activity_ms));
    note_listed(client, whole_list.then_some(&chats[..]));
    debug_threads(client, &me).await;
    Ok(chats)
}

/// The chats the last list read named, each with whether messaging is
/// turned off in it (a blocked bot's chat), for what would otherwise read
/// a chat's thread to learn it ([`bot_chat`], TASK-0893). None until a
/// list was read.
type Listed = std::collections::HashMap<String, std::collections::HashMap<String, bool>>;
static LISTED: std::sync::RwLock<Option<Listed>> = std::sync::RwLock::new(None);

/// Whose list: the account (and, in tests, the test server).
fn lister(client: &TeamsClient) -> String {
    let k = client.self_mri().unwrap_or_default().to_ascii_lowercase();
    #[cfg(any(test, feature = "test-support"))]
    if let Some((addr, id)) = crate::auth::token_hosts::test_route::id() {
        return format!("{k}@{addr}#{id}");
    }
    k
}

/// The last list read's chats, or None when it read only part of the
/// list (an older slice failed, or the slices ran past their cap): what a
/// partial list leaves out may still exist, so none counts as listed.
fn note_listed(client: &TeamsClient, chats: Option<&[ChatInfo]>) {
    let mut listed = LISTED.write().unwrap_or_else(|e| e.into_inner());
    let listed = listed.get_or_insert_with(Default::default);
    match chats {
        Some(chats) => {
            listed.insert(
                lister(client),
                chats
                    .iter()
                    .map(|c| (c.id.to_ascii_lowercase(), c.messaging_disabled))
                    .collect(),
            );
        }
        None => {
            listed.remove(&lister(client));
        }
    }
}

/// OST_DEBUG_THREADS=<id>,<id>,…: each named chat's thread as the chat
/// service has it, logged once a sign-in (TASK-0911: why Teams leaves some
/// meeting chats out of its list). Read only: its thread properties (each
/// value cut to 160 characters) and your own member entry.
async fn debug_threads(client: &TeamsClient, me: &str) {
    static DONE: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);
    let Ok(ids) = std::env::var("OST_DEBUG_THREADS") else {
        return;
    };
    let session = client.session();
    {
        let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
        if *done == Some(session) {
            return;
        }
        *done = Some(session);
    }
    for id in ids
        .split(',')
        .map(str::trim)
        .filter(|id| id.starts_with("19:"))
    {
        match super::thread_read::thread_view(client, id).await {
            Ok(v) => {
                let cut = |v: &serde_json::Value| {
                    let s = v.as_str().map_or_else(|| v.to_string(), str::to_string);
                    s.chars().take(160).collect::<String>()
                };
                let mut props: Vec<String> = v
                    .get("properties")
                    .and_then(|p| p.as_object())
                    .map(|o| o.iter().map(|(k, v)| format!("{k}={}", cut(v))).collect())
                    .unwrap_or_default();
                props.sort();
                let mine = v
                    .get("members")
                    .and_then(|m| m.as_array())
                    .and_then(|m| {
                        m.iter().find(|x| {
                            x.get("id")
                                .and_then(|i| i.as_str())
                                .is_some_and(|i| i.eq_ignore_ascii_case(me))
                        })
                    })
                    .map(cut);
                let members = v.get("members").and_then(|m| m.as_array()).map(Vec::len);
                tracing::info!(
                    "THREAD-DEBUG {id} type={:?} members={members:?} mine={mine:?} props=[{}]",
                    v.get("type"),
                    props.join(" | ")
                );
            }
            Err(e) => tracing::info!("THREAD-DEBUG {id} read failed: {e:#}"),
        }
    }
}

/// Whether the last list read named `chat_id`, and if so whether messaging
/// is off in it; None when no list was read yet.
fn listed(client: &TeamsClient, chat_id: &str) -> Option<Option<bool>> {
    LISTED
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|m| m.get(&lister(client)))
        .map(|m| m.get(&chat_id.to_ascii_lowercase()).copied())
}

/// Read messages from a specific chat thread and return structured data.
pub async fn read_messages_data(
    client: &TeamsClient,
    chat_id: &str,
    limit: usize,
) -> Result<Vec<MessageInfo>> {
    // Teams' message pages (the desktop's messages_url), following each
    // page's backward link until there are `limit` messages to show (the
    // TUI asks for more as you scroll up) or the history ends; a newest
    // page can hold only events (archival, favourite updates).
    let base = client.chat_service_url();
    let mut raw: Vec<serde_json::Value> = Vec::new();
    let mut sync: Option<String> = None;
    for _ in 0..(5 + limit / 50) {
        let url = super::messages::messages_url(&base, chat_id, limit.min(200), sync.as_deref());
        tracing::debug!("Reading messages from {}", url);
        let page: serde_json::Value = client
            .chat_get(&url)
            .await?
            .json()
            .await
            .context("Failed to parse messages response")?;
        raw.extend(page["messages"].as_array().cloned().unwrap_or_default());
        let shown = raw
            .iter()
            .filter(|m| {
                m["messagetype"]
                    .as_str()
                    .is_some_and(|t| t.starts_with("Text") || t.starts_with("RichText"))
                    && !m["content"].as_str().unwrap_or_default().is_empty()
            })
            .count();
        sync = page
            .get("_metadata")
            .and_then(super::messages::backward_token);
        if shown >= limit || sync.is_none() {
            break;
        }
    }
    let body = serde_json::json!({ "messages": raw });

    let me = client.self_mri().unwrap_or_default();
    let own_name = client.display_name();
    let mut result = Vec::new();
    // Messages come newest-first; show them oldest first.
    for m in body["messages"].as_array().into_iter().flatten().rev() {
        let Some(mut view) =
            super::messages::message_view(m, &me, own_name.as_deref().unwrap_or_default())
        else {
            continue;
        };
        // A meeting recording: Teams' words for it, not its XML's text
        // (which ends in the card's "Play" link), with its organizer.
        let kind = m["messagetype"].as_str().unwrap_or_default();
        if kind.starts_with("RichText/Media_CallRecording")
            || kind == "RichText/Media_CallLocalRecording"
        {
            let content = m["content"].as_str().unwrap_or_default();
            let organizer = match between(content, "<MeetingOrganizerId value=\"", "\"")
                .and_then(crate::identity::work_object_id)
            {
                Some(oid) => user_display_name(client, oid).await,
                None => None,
            };
            let Some(text) = recording_summary(content, organizer.as_deref()) else {
                continue;
            };
            view.text = text;
            // Teams' words, not the recording card's markup.
            view.html.clear();
            view.flow.clear();
        }
        if let Some(info) = tui_message(view, own_name.as_deref()) {
            result.push(info);
        }
    }

    Ok(result)
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod name_cache_tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn person(mri: &str, display: &str) -> ChatPerson {
        ChatPerson {
            mri: mri.into(),
            display: display.into(),
            given: String::new(),
            surname: String::new(),
        }
    }

    /// Kept chat names come back on the next start for the same account
    /// (members by roster version, profiles), owner-only, and another
    /// account's file is ignored.
    #[test]
    fn kept_names_round_trip_for_the_same_account_only() {
        // (Ids of this test's own: the caches are shared.)
        let chat = "19:keptnamestest0001@thread.v2";
        let who = "8:orgid:45454545-4545-4545-4545-000000000001";
        let me = "8:orgid:45454545-4545-4545-4545-00000000000f";
        let dir = std::env::temp_dir().join(format!(
            "ost-kept-names-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        let path = dir.join("chat-names.json");
        TITLE_MEMBERS
            .lock()
            .unwrap()
            .get_or_insert_with(Default::default)
            .insert(chat.into(), ("7".into(), vec![me.into(), who.into()]));
        TITLE_PROFILES
            .lock()
            .unwrap()
            .get_or_insert_with(Default::default)
            .insert(who.into(), (Instant::now(), person(who, "Kept Person")));
        save_kept_names(&path, me, &[(chat.to_string(), "7".to_string())]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        // A new run: empty caches.
        TITLE_MEMBERS.lock().unwrap().as_mut().unwrap().remove(chat);
        TITLE_PROFILES.lock().unwrap().as_mut().unwrap().remove(who);
        load_kept_names(&path, "8:orgid:someone-else");
        assert!(known_title_members(chat).is_empty());
        load_kept_names(&path, &me.to_ascii_uppercase());
        assert_eq!(
            known_title_members(chat),
            vec![me.to_string(), who.to_string()]
        );
        assert_eq!(known_person_name(who).as_deref(), Some("Kept Person"));
        // (Its roster version comes back too: a changed roster reads again.)
        assert_eq!(TITLE_MEMBERS.lock().unwrap().as_ref().unwrap()[chat].0, "7");
        // A profile from disk keeps its own read time when saved again (a
        // six-day-old one isn't made fresh by the save).
        let old_read = unix_now() - 6 * 24 * 3600;
        let mut kept: KeptNames = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        kept.people.get_mut(who).unwrap().0 = old_read;
        std::fs::write(&path, serde_json::to_vec(&kept).unwrap()).unwrap();
        TITLE_PROFILES.lock().unwrap().as_mut().unwrap().remove(who);
        load_kept_names(&path, me);
        save_kept_names(&path, me, &[(chat.to_string(), "7".to_string())]);
        let again: KeptNames = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(again.people[who].0, old_read);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_miss_is_skipped_until_it_expires_and_cleared_once_found() {
        let now = Instant::now();
        let mut m = NameMisses::default();
        assert!(!m.fresh("8:orgid:a", now));
        m.note("8:orgid:A", now + Duration::from_secs(60));
        assert!(m.fresh("8:orgid:a", now));
        assert!(m.fresh("8:ORGID:A", now + Duration::from_secs(59)));
        assert!(!m.fresh("8:orgid:a", now + Duration::from_secs(61)));
        m.clear("8:orgid:a");
        assert!(!m.fresh("8:orgid:a", now));
    }

    #[test]
    fn the_miss_list_drops_expired_entries_as_it_grows() {
        let past = Instant::now();
        let mut m = NameMisses::default();
        for i in 0..4096 {
            m.note(&format!("8:orgid:old{i}"), past);
        }
        m.note("8:orgid:new", Instant::now() + Duration::from_secs(600));
        assert_eq!(m.0.len(), 1);
    }

    #[test]
    fn known_names_are_used_and_only_the_rest_looked_up() {
        // (MRIs of this test's own: the caches are shared.)
        let profiled = "8:orgid:11111111-1111-1111-1111-000000000001";
        let messaged = "8:orgid:11111111-1111-1111-1111-000000000002";
        let unknown = "8:orgid:11111111-1111-1111-1111-000000000003";
        TITLE_PROFILES
            .lock()
            .unwrap()
            .get_or_insert_with(Default::default)
            .insert(
                profiled.into(),
                (Instant::now(), person(profiled, "Pat Profile")),
            );
        super::super::messages::remember_name(messaged, "Max Message");
        let wanted = names_wanted(
            &[
                // (MRIs match in any case.)
                profiled.replace("8:orgid:", "8:ORGID:"),
                messaged.into(),
                unknown.into(),
                unknown.into(),
                "28:bot".into(),
            ],
            Instant::now(),
        );
        assert_eq!(wanted, [profiled, messaged, unknown]);
        let (known, unnamed) = split_known(wanted);
        assert_eq!(known[profiled], "Pat Profile");
        assert_eq!(known[messaged], "Max Message");
        assert_eq!(unnamed, [unknown]);
    }

    #[test]
    fn failed_lookups_are_cached_for_a_while_and_found_names_remembered() {
        let found_mri = "8:orgid:22222222-2222-2222-2222-000000000001";
        let gone = "8:orgid:22222222-2222-2222-2222-000000000002";
        let throttled = "8:orgid:22222222-2222-2222-2222-000000000003";
        let now = Instant::now();
        let answers: std::collections::HashMap<_, _> = [
            (found_mri.to_string(), Ok("Fran Found".to_string())),
            (gone.to_string(), Err(false)),
            (throttled.to_string(), Err(true)),
        ]
        .into_iter()
        .collect();
        let named = settle_names(
            vec![found_mri.into(), gone.into(), throttled.into()],
            &answers,
            now,
        );
        assert_eq!(named.len(), 1);
        assert_eq!(named[found_mri], "Fran Found");
        // Remembered: the next lookup needs no request.
        assert_eq!(cached_person_name(found_mri).as_deref(), Some("Fran Found"));
        let all = [
            found_mri.to_string(),
            gone.to_string(),
            throttled.to_string(),
        ];
        // Not asked for again on the next reload...
        assert_eq!(names_wanted(&all, now), [found_mri]);
        // ...a failed request's people after a minute, the unknown after ten.
        assert_eq!(
            names_wanted(&all, now + NAME_ERROR_TTL + Duration::from_secs(1)),
            [found_mri, throttled]
        );
        assert_eq!(
            names_wanted(&all, now + NAME_MISS_TTL + Duration::from_secs(1)),
            [found_mri, gone, throttled]
        );
    }

    #[test]
    fn a_graph_batch_reply_is_read_per_person() {
        let chunk = [
            ("8:orgid:a".to_string(), "a".to_string()),
            ("8:orgid:b".to_string(), "b".to_string()),
            ("8:orgid:c".to_string(), "c".to_string()),
            ("8:orgid:d".to_string(), "d".to_string()),
        ];
        let reply = serde_json::json!({ "responses": [
            { "id": "2", "status": 404, "body": { "error": {} } },
            { "id": "0", "status": 200, "body": { "displayName": "Ann" } },
            { "id": "1", "status": 429, "body": {} },
            { "id": "9", "status": 200, "body": { "displayName": "Nobody asked" } },
        ] });
        let got = batch_names(&chunk, Some(&reply));
        assert_eq!(got[0], ("8:orgid:a".into(), Ok("Ann".into())));
        assert_eq!(got[1], ("8:orgid:b".into(), Err(true)));
        assert_eq!(got[2], ("8:orgid:c".into(), Err(false)));
        // (No answer for it: as if its request failed.)
        assert_eq!(got[3], ("8:orgid:d".into(), Err(true)));
        // The whole batch failed: everyone may be asked again shortly.
        assert!(
            batch_names(&chunk, None)
                .iter()
                .all(|(_, r)| *r == Err(true))
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod chat_name_tests {
    use super::other_member_oid;

    const ME: &str = "4287e791-1b98-4963-8b94-281c50472683";
    const THEM: &str = "5050c9d6-b8a7-41f2-830a-0c51777b7dc3";

    #[test]
    fn finds_the_other_member_in_either_position() {
        let id = format!("19:{ME}_{THEM}@unq.gbl.spaces");
        assert_eq!(other_member_oid(&id, ME).as_deref(), Some(THEM));
        let id = format!("19:{THEM}_{ME}@unq.gbl.spaces");
        assert_eq!(other_member_oid(&id, ME).as_deref(), Some(THEM));
    }

    #[test]
    fn rejects_other_shapes() {
        assert_eq!(other_member_oid("19:abc@thread.v2", ME), None);
        let id = format!("19:{THEM}_{THEM}@unq.gbl.spaces");
        assert_eq!(other_member_oid(&id, ME), None);
        let id = format!("19:{ME}_../users@unq.gbl.spaces");
        assert_eq!(other_member_oid(&id, ME), None);
    }
}

/// Bring the kept older slices of the chat list up to date with its first
/// page: a chat that changes (hidden or shown by any client, a new message)
/// is on the first page then, and once newer changes push it back into the
/// older slices its kept copy must be the changed one, not the one read when
/// the slices were kept (a burst of hides showed chats again), and a chat
/// that was on the first page then must be kept too (it went missing from
/// the list). Whether the kept slices changed.
fn refresh_older(older: &mut Vec<serde_json::Value>, first: &[serde_json::Value]) -> bool {
    let id = |c: &serde_json::Value| c.get("id").and_then(|i| i.as_str()).map(str::to_string);
    let mut at: std::collections::HashMap<String, usize> = older
        .iter()
        .enumerate()
        .filter_map(|(n, c)| Some((id(c)?, n)))
        .collect();
    let mut changed = false;
    for new in first {
        let Some(i) = id(new) else { continue };
        match at.get(&i) {
            Some(&n) if older[n] == *new => {}
            Some(&n) => {
                older[n] = new.clone();
                changed = true;
            }
            None => {
                at.insert(i, older.len());
                older.push(new.clone());
                changed = true;
            }
        }
    }
    changed
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod bot_chat_tests {
    use super::{Conversation, bot_one_on_one};
    use serde_json::json;

    fn conv(v: serde_json::Value) -> Conversation {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn a_bots_one_on_one_is_known_by_its_sender_or_who_added_you() {
        let id = "19:4287e791-1b98-4963-8b94-281c50472683_358f0194-6b0e-4dd3-af35-c24fe8a9ec87@unq.gbl.spaces";
        // Workflows (ost-test1, 2026-11-27): the bot wrote last.
        let sent = conv(
            json!({ "id": id, "lastMessage": { "from": "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/contacts/28:358f0194-6b0e-4dd3-af35-c24fe8a9ec87" } }),
        );
        assert!(bot_one_on_one(id, &sent));
        let added = conv(
            json!({ "id": id, "properties": { "addedBy": "28:358F0194-6B0E-4DD3-AF35-C24FE8A9EC87" } }),
        );
        assert!(bot_one_on_one(id, &added));
        // A person's 1:1 and a group chat aren't.
        let person = conv(
            json!({ "id": id, "lastMessage": { "from": "https://x/v1/users/ME/contacts/8:orgid:358f0194-6b0e-4dd3-af35-c24fe8a9ec87" } }),
        );
        assert!(!bot_one_on_one(id, &person));
        assert!(!bot_one_on_one("19:abc@thread.v2", &added));
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod older_slice_tests {
    use super::refresh_older;
    use serde_json::json;

    #[test]
    fn kept_slices_take_the_first_pages_copy() {
        let mut older = vec![
            json!({ "id": "19:a", "properties": {} }),
            json!({ "id": "19:b", "properties": {} }),
        ];
        let first = vec![
            json!({ "id": "19:new", "properties": {} }),
            json!({ "id": "19:b", "properties": { "historyHiddenTime": "1" } }),
        ];
        assert!(refresh_older(&mut older, &first));
        assert_eq!(older[0], json!({ "id": "19:a", "properties": {} }));
        assert_eq!(older[1]["properties"]["historyHiddenTime"], "1");
        // A chat only on the first page is kept too, for when it leaves it.
        assert_eq!(older[2]["id"], "19:new");
        // Nothing more to take: no change.
        assert!(!refresh_older(&mut older, &first));
        assert_eq!(older.len(), 3);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tui_message_tests {
    use super::*;

    const ME: &str = "8:orgid:4287e791-1b98-4963-8b94-281c50472683";
    const OWN: &str = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/contacts/8:orgid:4287e791-1b98-4963-8b94-281c50472683";

    fn show(m: serde_json::Value) -> Option<MessageInfo> {
        tui_message(
            super::super::messages::message_view(&m, ME, "")?,
            Some("OST Test 1"),
        )
    }

    #[test]
    fn senders_as_the_tui_shows_them() {
        let text = |name: &str, from: &str| serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": "<p>hi</p>", "imdisplayname": name, "from": from});
        assert_eq!(
            show(text("Randy Northrup", "https://x/contacts/8:orgid:aaaa"))
                .unwrap()
                .sender,
            "Randy Northrup"
        );
        // A blank name on your own message shows your name…
        assert_eq!(show(text("", OWN)).unwrap().sender, "OST Test 1");
        // …and someone else's shows as Unknown.
        assert_eq!(
            show(text(" ", &OWN.replace("4287e791", "00000000")))
                .unwrap()
                .sender,
            "Unknown"
        );
    }

    #[test]
    fn recordings_read_as_teams_words_them() {
        // As the service sent OST calendar test's recording (trimmed).
        let done = r#"<URIObject type="Video.2/CallRecording.1"><RecordingStatus status="Success" code="200"></RecordingStatus><Title>OST calendar test created from OST</Title><a href="https://x">Play</a><RecordingContent duration="00:01:05.120" contentTypes="Recording"/><MeetingOrganizerId value="8:orgid:nobody" /></URIObject>"#;
        let s = recording_summary(done, None).unwrap();
        assert_eq!(s, "Recording · OST calendar test created from OST · 1m 5s");
        assert_eq!(
            recording_summary(done, Some("OST Test 1")).unwrap(),
            "Recording · OST calendar test created from OST · 1m 5s · organizer OST Test 1"
        );
        assert!(!s.contains("Play"));
        assert_eq!(
            recording_summary(
                r#"<URIObject><RecordingStatus status="Initial" code="0"/></URIObject>"#,
                None
            )
            .unwrap(),
            "Recording has started"
        );
        assert_eq!(
            recording_summary(
                r#"<URIObject><RecordingStatus status="ChunkFinished" code="202"/></URIObject>"#,
                None
            )
            .unwrap(),
            "Recording stopped. Saving recording…"
        );
    }

    #[test]
    fn mentions_keep_their_names() {
        // "OST test 54" as the service holds it: one person mentioned in
        // two parts. (Its neighbour "OST test 54: mention for check" really
        // has no mention in its content: nothing was lost on the way.)
        let m = serde_json::json!({"id": "1", "messagetype": "RichText/Html", "from": OWN, "imdisplayname": "OST Test 1",
            "content": "<p>OST test 54: mention for <span itemtype=\"http://schema.skype.com/Mention\" itemscope=\"\" itemid=\"0\">Randy</span>&nbsp;<span itemtype=\"http://schema.skype.com/Mention\" itemscope=\"\" itemid=\"1\">Northrup</span>&nbsp;check</p>",
            "properties": {"mentions": "[{\"@type\":\"http://schema.skype.com/Mention\",\"itemid\":0,\"mri\":\"8:orgid:5050c9d6-b8a7-41f2-830a-0c51777b7dc3\",\"mentionType\":\"person\",\"displayName\":\"Randy\"},{\"@type\":\"http://schema.skype.com/Mention\",\"itemid\":1,\"mri\":\"8:orgid:5050c9d6-b8a7-41f2-830a-0c51777b7dc3\",\"mentionType\":\"person\",\"displayName\":\"Northrup\"}]"}});
        assert_eq!(
            show(m).unwrap().content,
            "OST test 54: mention for Randy Northrup check"
        );
    }

    #[test]
    fn no_raw_json_or_card_buttons() {
        // A system event shows as Teams' sentence, not its JSON.
        let event = serde_json::json!({"id": "2", "messagetype": "ThreadActivity/AddMember",
            "content": "<addmember><eventtime>1</eventtime><initiator>8:orgid:a</initiator><target>8:orgid:b</target></addmember>",
            "from": "https://x/contacts/8:orgid:a"});
        if let Some(m) = show(event) {
            assert!(
                !m.content.starts_with('{') && !m.content.contains("<addmember>"),
                "{}",
                m.content
            );
        }
        // Deleted messages and empty ones aren't listed.
        assert!(show(serde_json::json!({"id": "3", "messagetype": "RichText/Html", "content": "", "from": OWN})).is_none());
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod strip_html_tests {
    use super::strip_html;

    #[test]
    fn strips_tags_and_decodes_entities_once() {
        assert_eq!(strip_html("<p>Tom &amp; Jerry</p>"), "Tom & Jerry");
        assert_eq!(
            strip_html("<p>write &amp;lt;b&amp;gt;</p>"),
            "write &lt;b&gt;"
        );
        assert_eq!(strip_html("a&nbsp;&lt;b&gt;"), "a <b>");
    }

    #[test]
    fn style_and_script_bodies_are_not_text() {
        // C-03: `<style>&lt;img …&gt;</style>` left a live `<img>` in the
        // text of a forward or a status note.
        assert_eq!(
            strip_html(r#"<style>&lt;img src="https://e.example/p"&gt;</style>hi"#),
            "hi"
        );
        assert_eq!(
            strip_html("a<script>&lt;b&gt;</script>b<STYLE>x</STYLE>c"),
            "abc"
        );
        // A comment-split tag name is no style tag (as a browser reads it:
        // the tag `st<!--x--`, then text).
        assert_eq!(strip_html("<st<!--x-->yle>x</style>"), "yle>x");
    }

    #[test]
    fn typed_markup_comes_out_as_the_text_that_was_typed() {
        // A stock Teams client sends typed markup entity-escaped; the
        // preview, banner and search show exactly what was typed, as plain
        // text (never parsed as markup again).
        let typed = "<p>&lt;img src=&quot;https://example.invalid/x&quot;&gt;</p>";
        assert_eq!(
            strip_html(typed),
            r#"<img src="https://example.invalid/x">"#
        );
        assert_eq!(strip_html("<p>&lt;b&gt;hi&lt;/b&gt;</p>"), "<b>hi</b>");
        assert_eq!(strip_html("<p>it&#39;s</p>"), "it's");
        // Real tags never survive, nor their attributes.
        assert_eq!(
            strip_html(r#"<img src="https://example.invalid/x"><b>hi</b>"#),
            "hi"
        );
        assert_eq!(
            strip_html(r#"<a href="https://x">link</a> text"#),
            "link text"
        );
    }
}

/// The conversation that holds your Calls history.
pub const CALL_LOGS: &str = "48:calllogs";

/// Someone else in a call, as its log names them.
#[derive(Debug, Clone, Default, serde::Serialize, PartialEq, Eq)]
pub struct CallParticipant {
    pub mri: String,
    /// The log's display name (often empty: the app looks people up).
    pub name: String,
    /// Their given name, which Teams puts in a group call's name (filled
    /// in by the app).
    pub given: String,
}

/// One row of the Calls history (from the `48:calllogs` stream), with what
/// Teams' call log model (CallLogDbRow / CallLogItem) works out of it.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct CallRecord {
    /// The log message's id (what Remove from view and Report call name).
    pub message_id: String,
    pub call_id: String,
    /// "incoming" or "outgoing".
    pub direction: String,
    /// "accepted", "missed", "declined", … as the service reports it.
    pub state: String,
    /// "twoParty" or "multiParty".
    pub call_type: String,
    pub start_time: String,
    pub connect_time: Option<String>,
    pub end_time: Option<String>,
    /// How long it was connected, in whole milliseconds (Teams'
    /// durationInMs: end minus connect, none for a voicemail).
    pub duration_ms: i64,
    /// The chat the call was in (a group chat's or meeting's), if any.
    pub thread_id: String,
    /// Teams' isGroupCall: a multi-party call in a chat, or with more than
    /// one other person.
    pub is_group: bool,
    /// The person Teams resolves the call to (its `person` and
    /// resolvedDisplayName): whoever you called, or who called you. Your
    /// own id when the log names you as the target of a call you placed.
    pub peer_mri: String,
    pub peer_name: String,
    /// The person is a phone number (a `4:` MRI, Teams' isPstn): named by
    /// the number as Teams shows it ("+1 805-555-0100") when the log has no
    /// other name for it.
    pub pstn: bool,
    /// A phone number's number as Teams shows it (what Add contact puts in
    /// Phone), whatever the log names it; empty for anyone else.
    pub peer_number: String,
    /// Who placed the call.
    pub originator_mri: String,
    pub originator_name: String,
    /// The others in the call, without you and bots.
    pub participants: Vec<CallParticipant>,
    /// Who transferred the call to you, when Teams says so ("Transferred
    /// by …": a transferor, no transfer target, neither you nor the call's
    /// person; none on a parked call).
    pub transferor_mri: String,
    pub transferor_name: String,
    /// The call's chat topic (Teams' groupCall.title; filled in by the
    /// app), which names a group call.
    pub title: String,
    /// Whether you can still read the call's chat (Teams' isUserMember).
    pub member: bool,
    /// An unread missed call (its activity not yet opened; filled in by the
    /// app), and that activity's id.
    pub unread: bool,
    pub activity_id: String,
    /// The voicemail the caller left (Teams' voicemailMetadata: the call
    /// history service puts it on the missed call's log, one entry for
    /// both, MC1485056).
    pub voicemail: Option<CallVoicemail>,
}

/// A call log's voicemail (`properties.voicemail` in the call history
/// service's reply).
#[derive(Debug, Clone, Default, serde::Serialize, PartialEq, Eq)]
pub struct CallVoicemail {
    /// The voicemail's message id (Teams' voicemail fetch and read state).
    pub message_id: String,
    pub call_id: String,
    /// Its mail item's Internet message id (how Teams finds its audio and
    /// transcript).
    pub internet_message_id: String,
    pub start_time: String,
    pub end_time: String,
    /// How long it is, in whole milliseconds.
    pub duration_ms: i64,
    /// "M365", "DL"… (Teams' voicemailGroupType).
    pub group_type: String,
}

/// A message's voicemail, unless deleted (Teams' voicemailMetadata
/// resolver leaves a deleted one out).
fn voicemail_of(m: &serde_json::Value) -> Option<CallVoicemail> {
    let v = m
        .pointer("/properties/voicemail")
        .filter(|v| v.is_object())?;
    if v.get("isDeleted").and_then(|d| d.as_bool()) == Some(true) {
        return None;
    }
    let s = |k: &str| {
        v.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let (start_time, end_time) = (s("startTime"), s("endTime"));
    let duration_ms = match (call_time_ms(&start_time), call_time_ms(&end_time)) {
        (Some(a), Some(b)) if b > a => b - a,
        _ => 0,
    };
    Some(CallVoicemail {
        message_id: s("messageId"),
        call_id: s("voicemailCallId"),
        internet_message_id: s("voicemailInternetMessageId"),
        start_time,
        end_time,
        duration_ms,
        group_type: s("voicemailGroupType"),
    })
}

/// Recent calls, newest first, as Teams lists them: `limit` log messages
/// at most, read 100 at a time as far back as the service keeps them
/// (Teams lists the whole history).
pub async fn call_history(client: &TeamsClient, limit: usize) -> Result<Vec<CallRecord>> {
    let base = client.chat_service_url();
    let mut url = format!(
        "{base}/v1/users/ME/conversations/{CALL_LOGS}/messages?pageSize=100&view=msnp24Equivalent"
    );
    let mut messages: Vec<serde_json::Value> = Vec::new();
    loop {
        let v: serde_json::Value = client
            .chat_get(&url)
            .await?
            .json()
            .await
            .context("Call history reply")?;
        let page = v
            .get("messages")
            .and_then(|m| m.as_array())
            .cloned()
            .unwrap_or_default();
        let empty = page.is_empty();
        messages.extend(page);
        // The next (older) page, on the chat service only.
        let next = v
            .pointer("/_metadata/backwardLink")
            .and_then(|l| l.as_str())
            .filter(|l| l.starts_with(&base) && !l.contains(['#', ' ']));
        match next {
            Some(n) if !empty && messages.len() < limit => url = n.to_string(),
            _ => break,
        }
    }
    let me = client.self_mri().unwrap_or_default();
    Ok(call_records(
        &serde_json::json!({ "messages": messages }),
        &me,
    ))
}

/// Teams' call history page size (callHistorySyncSettings
/// historicalSyncFetchSize).
pub const CALL_HISTORY_PAGE: usize = 100;

/// The Calls history as Teams 26304 reads it: the calling service behind
/// the chat service aggregator (`calling/users/me/callhistory`, a page of
/// [`CALL_HISTORY_PAGE`], older pages by the reply's
/// `backwardSyncContinuationToken` in `x-ms-continuation`), each call's log
/// with the voicemail left on it; at most `limit` logs (Teams'
/// callHistoryItemLimits.personal).
pub async fn call_history_service(client: &TeamsClient, limit: usize) -> Result<Vec<CallRecord>> {
    let csa = client.csa_base();
    let url = call_history_url(&csa);
    let token =
        crate::auth::oauth::access_token_for("https://chatsvcagg.teams.microsoft.com/.default")
            .await?;
    let mut messages: Vec<serde_json::Value> = Vec::new();
    let mut continuation: Option<String> = None;
    loop {
        let mut rq = client
            .http()
            .get(&url)
            .bearer_auth(&token)
            .header("Accept", "application/json")
            .header("x-ms-client-type", "windows")
            .header("x-ms-client-version", "1415/26092208401");
        if let Some(c) = &continuation {
            rq = rq.header("x-ms-continuation", c);
        }
        let v: serde_json::Value = rq
            .send()
            .await?
            .error_for_status()
            .context("Call history")?
            .json()
            .await
            .context("Call history reply")?;
        let page = v
            .get("messages")
            .and_then(|m| m.as_array())
            .cloned()
            .unwrap_or_default();
        let empty = page.is_empty();
        messages.extend(page);
        continuation = v
            .pointer("/_metadata/backwardSyncContinuationToken")
            .and_then(|t| t.as_str())
            .filter(|t| !t.is_empty() && !t.contains(['\r', '\n']))
            .map(str::to_string);
        if empty || continuation.is_none() || messages.len() >= limit {
            break;
        }
    }
    messages.truncate(limit);
    let me = client.self_mri().unwrap_or_default();
    Ok(call_records(
        &serde_json::json!({ "messages": messages }),
        &me,
    ))
}

/// The call history service's URL under the account's CSA base
/// ([`TeamsClient::csa_base`]; Teams' `Rpr`).
pub fn call_history_url(csa: &str) -> String {
    format!("{csa}/api/v1/calling/users/me/callhistory?pageSize={CALL_HISTORY_PAGE}")
}

/// Remove a call from your history (Teams' Remove from view): its log
/// message gets `isDeleted`, which every client then leaves out.
pub async fn remove_call(client: &TeamsClient, message_id: &str) -> Result<()> {
    if message_id.is_empty() || !message_id.chars().all(|c| c.is_ascii_digit()) {
        anyhow::bail!("Not a call log message id");
    }
    let base = format!(
        "{}/v1/users/ME/conversations/{CALL_LOGS}/messages/{message_id}",
        client.chat_service_url()
    );
    let m: serde_json::Value = client
        .chat_get(&base)
        .await?
        .json()
        .await
        .context("Call log message")?;
    let log = m
        .pointer("/properties/call-log")
        .context("No call log in that message")?;
    let mut log: serde_json::Value = match log {
        serde_json::Value::String(s) => serde_json::from_str(s).context("Call log")?,
        v => v.clone(),
    };
    let obj = log.as_object_mut().context("Call log isn't an object")?;
    obj.insert("isDeleted".into(), serde_json::Value::Bool(true));
    client
        .chat_request(
            reqwest::Method::PUT,
            &format!("{base}/properties?name=call-log"),
            &serde_json::json!({ "call-log": log.to_string() }),
        )
        .await?;
    Ok(())
}

/// Report a call to Microsoft (Teams' Report a concern: middle tier
/// `beta/reports`). `reported` is the other person, none for a group call.
pub async fn report_call(
    client: &TeamsClient,
    message_id: &str,
    reported: Option<&str>,
    comment: &str,
) -> Result<()> {
    let (base, token) = super::tabs::middle_tier(client).await?;
    let body = serde_json::json!({
        "reportType": "Call",
        "reportTimestamp": jiff::Timestamp::now().to_string(),
        "reportedUsers": reported.into_iter().collect::<Vec<_>>(),
        "messageId": message_id,
        "category": "Security",
        "comment": comment,
    });
    let r = client
        .http()
        .post(format!("{base}/beta/reports"))
        .bearer_auth(&token)
        .header("x-ms-client-caller", "Mutation:reportCall")
        .json(&body)
        .send()
        .await
        .context("Report call")?;
    if !r.status().is_success() {
        anyhow::bail!("Report call: HTTP {}", r.status().as_u16());
    }
    Ok(())
}

/// A call log's time in milliseconds since 1970 (as a browser's Date reads
/// it: the fraction past milliseconds dropped).
pub fn call_time_ms(iso: &str) -> Option<i64> {
    iso.parse::<jiff::Timestamp>()
        .ok()
        .map(|t| t.as_millisecond())
}

/// The rows of a `48:calllogs` reply, as Teams' reduceCallHistoryMessages
/// keeps them: only call logs (a personal attendant's log belongs to its
/// call), none removed from view, no screen sharing sessions, no call park
/// pickups, and no outgoing call that reached nobody (a Meet now you were
/// alone in); one row per call and leg.
pub fn call_records(reply: &serde_json::Value, me: &str) -> Vec<CallRecord> {
    let logs: Vec<(String, serde_json::Value, Option<CallVoicemail>)> = reply
        .get("messages")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .filter(|m| {
            // Text (and HTML) messages are the calls; the rest are a
            // call's transcript, recording or attendant log.
            // (the chat service says `messagetype`, the call history
            // service `messageType`)
            matches!(
                m.get("messagetype")
                    .and_then(|t| t.as_str())
                    .or_else(|| m.get("messageType").and_then(|t| t.as_str())),
                Some("Text" | "RichText/Html" | "RichText")
            )
        })
        .filter_map(|m| {
            let log = m.pointer("/properties/call-log")?;
            let log = match log {
                serde_json::Value::String(s) => serde_json::from_str(s).ok()?,
                v => v.clone(),
            };
            let id = m.get("id").and_then(|i| i.as_str()).unwrap_or_default();
            Some((id.to_string(), log, voicemail_of(m)))
        })
        .collect();
    let deleted: std::collections::HashSet<String> = logs
        .iter()
        .filter(|(_, l, _)| l.get("isDeleted").and_then(|d| d.as_bool()) == Some(true))
        .filter_map(|(_, l, _)| l.get("callId").and_then(|c| c.as_str()).map(String::from))
        .collect();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    logs.iter()
        .filter_map(|(id, l, vm)| {
            let mut r = parse_call_log(id, l, me)?;
            r.record.voicemail = vm.clone();
            Some(r)
        })
        .filter(|r| !deleted.contains(&r.record.call_id))
        .filter(|r| seen.insert(format!("{}-{}", r.record.call_id, r.leg)))
        .map(|r| r.record)
        .collect()
}

/// A parsed log and its leg (Teams keys a row by call and leg).
struct ParsedLog {
    record: CallRecord,
    leg: String,
}

fn parse_call_log(message_id: &str, v: &serde_json::Value, me: &str) -> Option<ParsedLog> {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
    let direction = s("callDirection")?;
    let start_time = s("startTime")?;
    let participant = |k: &str, id_key: &str| -> Option<(String, String, String)> {
        let p = v.get(k).filter(|p| p.is_object());
        let id = p
            .and_then(|p| p.get("id"))
            .and_then(|i| i.as_str())
            .map(str::to_string)
            .or_else(|| s(id_key))?;
        let name = p
            .and_then(|p| p.get("displayName"))
            .and_then(|n| n.as_str())
            .unwrap_or_default()
            .to_string();
        let kind = p
            .and_then(|p| p.get("type"))
            .and_then(|n| n.as_str())
            .unwrap_or_default()
            .to_string();
        Some((id, name, kind))
    };
    let originator = participant("originatorParticipant", "originator");
    let target = participant("targetParticipant", "target");
    let outgoing = direction.eq_ignore_ascii_case("outgoing");
    let state = s("callState").unwrap_or_default();
    let missed = !outgoing && state.eq_ignore_ascii_case("missed");
    let session = s("sessionType").unwrap_or_default();
    if session.eq_ignore_ascii_case("screenSharing") {
        return None;
    }
    if target
        .as_ref()
        .is_some_and(|t| t.2.eq_ignore_ascii_case("callParkService"))
    {
        return None;
    }
    // The others: participantList without you and bots, a personal
    // attendant first (Teams' participantList getter).
    let list = v.get("participantList").and_then(|p| p.as_array());
    let is_attendant = |p: &serde_json::Value| {
        p.get("type")
            .and_then(|t| t.as_str())
            .is_some_and(|t| t.eq_ignore_ascii_case("personalattendant"))
    };
    let mut people: Vec<(bool, CallParticipant)> = list
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let mri = p.get("id")?.as_str()?.to_string();
            let name = p
                .get("displayName")
                .and_then(|n| n.as_str())
                .unwrap_or_default()
                .to_string();
            Some((
                is_attendant(p),
                CallParticipant {
                    mri,
                    name,
                    given: String::new(),
                },
            ))
        })
        .filter(|(_, p)| p.mri != me && !p.mri.starts_with("28:"))
        .collect();
    // (a stable sort: the attendant first, the rest in the log's order)
    people.sort_by_key(|(attendant, _)| !attendant);
    let participants: Vec<CallParticipant> = people.into_iter().map(|(_, p)| p).collect();
    // isOutgoingCallWithNoTarget: a call you placed that reached nobody.
    if outgoing && target.is_none() && participants.is_empty() {
        return None;
    }
    let thread_id = s("threadId").unwrap_or_default();
    let call_type = s("callType").unwrap_or_default();
    let multi = call_type.eq_ignore_ascii_case("multiParty");
    let is_group = multi && (participants.len() > 1 || !thread_id.is_empty());
    // The person (Teams' yT): with both ends, the target when you placed
    // it, else whoever placed it; a call to one other person in a chat,
    // them; a missed call, its caller.
    let person = match (&originator, &target) {
        (Some(o), Some(t)) => Some(if o.0.contains(me) && !me.is_empty() {
            t.clone()
        } else {
            o.clone()
        }),
        (_, None) if outgoing && participants.len() == 1 => Some((
            participants[0].mri.clone(),
            participants[0].name.clone(),
            String::new(),
        )),
        (Some(o), _) if missed => Some(o.clone()),
        _ => None,
    };
    let (peer_mri, mut peer_name) = person.map(|p| (p.0, p.1)).unwrap_or_default();
    let pstn = !is_group && peer_mri.starts_with("4:");
    let peer_number = if pstn {
        crate::calling::phone_audio::phone_display(&peer_mri[2..])
    } else {
        String::new()
    };
    if pstn {
        let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
        if peer_name.trim().is_empty() || digits(&peer_name) == digits(&peer_mri[2..]) {
            peer_name = peer_number.clone();
        }
    }
    let connect_time = s("connectTime");
    let end_time = s("endTime");
    let voicemail = target
        .as_ref()
        .is_some_and(|t| t.2.eq_ignore_ascii_case("voicemail"));
    let duration_ms = match v.get("durationInSeconds").and_then(|d| {
        d.as_f64()
            .or_else(|| d.as_str().and_then(|s| s.parse::<f64>().ok()))
    }) {
        Some(secs) => (secs * 1000.0) as i64,
        None => match (&connect_time, &end_time) {
            (Some(c), Some(e)) if !voicemail => match (call_time_ms(c), call_time_ms(e)) {
                (Some(c), Some(e)) => e - c,
                _ => 0,
            },
            _ => 0,
        },
    };
    // Teams' isParkedCall, transferorParticipant, transferTargetParticipant
    // and showTransferorAsCallHistoryDescription.
    let kind_of = |p: Option<&serde_json::Value>| {
        p.and_then(|p| p.get("type"))
            .and_then(|t| t.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let park = v
        .pointer("/transferInfo/parkType")
        .and_then(|t| t.as_str())
        .unwrap_or_default();
    let parked = (!park.is_empty() && park != "none" && park != "Unknown")
        || [
            target.as_ref().map(|t| t.2.clone()).unwrap_or_default(),
            originator.as_ref().map(|o| o.2.clone()).unwrap_or_default(),
            kind_of(v.pointer("/callAttributes/transferor")),
        ]
        .iter()
        .any(|k| k == "callParkService");
    let transferor = v
        .pointer("/callAttributes/transferor")
        .filter(|t| t.is_object())
        .or_else(|| {
            v.pointer("/transferInfo/transferor")
                .filter(|t| t.is_object())
        })
        .filter(|_| !parked);
    let transfer_target = !parked
        && v.pointer("/transferInfo/transferTarget")
            .is_some_and(|t| t.is_object());
    let (transferor_mri, transferor_name) = match transferor {
        Some(t) if !transfer_target => {
            let id = t.get("id").and_then(|i| i.as_str()).unwrap_or_default();
            if id.is_empty() || id == me || id == peer_mri || id.starts_with("28:") {
                (String::new(), String::new())
            } else {
                let name = t.get("displayName").and_then(|n| n.as_str());
                (id.to_string(), name.unwrap_or_default().to_string())
            }
        }
        _ => (String::new(), String::new()),
    };
    let (originator_mri, originator_name) = originator.map(|o| (o.0, o.1)).unwrap_or_default();
    let call_id = s("callId").unwrap_or_default();
    Some(ParsedLog {
        leg: s("userParticipantId").unwrap_or_default(),
        record: CallRecord {
            message_id: message_id.to_string(),
            call_id,
            direction: direction.to_ascii_lowercase(),
            state,
            call_type,
            start_time,
            connect_time,
            end_time,
            duration_ms,
            thread_id,
            is_group,
            peer_mri,
            peer_name,
            pstn,
            peer_number,
            originator_mri,
            originator_name,
            participants,
            transferor_mri,
            transferor_name,
            ..CallRecord::default()
        },
    })
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod call_log_tests {
    use super::{call_records, call_time_ms};

    const ME: &str = "8:orgid:4287e791-1b98-4963-8b94-281c50472683";
    const T3: &str = "8:orgid:01c4860d-5776-4b16-8736-6a739fcc8b34";
    const T2: &str = "8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5";

    fn reply(logs: &[(&str, &str, serde_json::Value)]) -> serde_json::Value {
        serde_json::json!({ "messages": logs.iter().map(|(id, kind, log)| serde_json::json!({
            "id": id, "messagetype": kind, "properties": { "call-log": log.to_string() }
        })).collect::<Vec<_>>() })
    }

    fn p(id: &str, name: Option<&str>) -> serde_json::Value {
        serde_json::json!({"id": id, "type": "default", "displayName": name})
    }

    #[test]
    fn rows_as_teams_lists_them() {
        // ost-test1's history of 2026-11-27, as the service holds it
        // (trimmed): a Meet now alone (no target, nobody else), a call in
        // "OST TEST 348 ost" (target: you), a missed one there, a group
        // call in a chat without a topic, a 1:1 call and a personal
        // attendant's log.
        let alone = serde_json::json!({"startTime": "2026-11-27T14:30:24.2567883Z", "connectTime": "2026-11-27T14:30:24.7715567Z", "endTime": "2026-11-27T14:31:23.092523Z",
            "callDirection": "outgoing", "callType": "multiParty", "callState": "accepted", "userParticipantId": "d6e3", "originator": ME, "target": null,
            "originatorParticipant": p(ME, Some("OST Test 1")), "targetParticipant": null, "callId": "ebe3",
            "participants": [ME], "participantList": [p(ME, None)], "threadId": "19:6b5a@thread.v2", "sessionType": "default"});
        let meeting = serde_json::json!({"startTime": "2026-11-27T12:46:29.6005548Z", "connectTime": "2026-11-27T12:46:34.3217729Z", "endTime": "2026-11-27T12:49:42.5531783Z",
            "callDirection": "outgoing", "callType": "multiParty", "callState": "accepted", "userParticipantId": "663a", "originator": ME, "target": ME,
            "originatorParticipant": p(ME, Some("OST Test 1")), "targetParticipant": p(ME, None), "callId": "f935",
            "participantList": [p(T3, None), p(ME, None), p(T2, None)], "threadId": "19:68dc@thread.v2", "sessionType": "default"});
        let missed = serde_json::json!({"startTime": "2026-11-27T12:31:39.3252979Z", "connectTime": null, "endTime": "2026-11-27T12:32:35.3393575Z",
            "callDirection": "incoming", "callType": "multiParty", "callState": "missed", "userParticipantId": "b41f", "originator": T3, "target": ME,
            "originatorParticipant": p(T3, Some("OST Test 3")), "targetParticipant": p(ME, None), "callId": "0287",
            "participantList": [p(T3, None)], "threadId": "19:7e81@thread.v2", "sessionType": "default"});
        let group = serde_json::json!({"startTime": "2026-11-27T08:10:06.474375Z", "connectTime": "2026-11-27T08:10:09.294559Z", "endTime": "2026-11-27T08:11:18.8290945Z",
            "callDirection": "outgoing", "callType": "multiParty", "callState": "accepted", "userParticipantId": "e4a5", "originator": ME, "target": T3,
            "originatorParticipant": p(ME, Some("OST Test 1")), "targetParticipant": p(T3, None), "callId": "5490",
            "participantList": [p(ME, None), p(T3, None), p(T2, None), p("28:bot", None)], "threadId": "19:b160@thread.v2", "sessionType": "default"});
        let one = serde_json::json!({"startTime": "2026-11-27T07:09:11Z", "connectTime": "2026-11-27T07:09:15.100Z", "endTime": "2026-11-27T07:11:48.900Z",
            "callDirection": "incoming", "callType": "twoParty", "callState": "accepted", "originator": T3, "target": ME,
            "originatorParticipant": p(T3, Some("OST Test 3")), "targetParticipant": p(ME, None), "callId": "c1"});
        let attendant = serde_json::json!({"attendantName": "PersonalAttendant", "startTime": "2026-11-22T16:06:10Z"});
        let r = reply(&[
            ("10", "Text", alone),
            ("9", "Text", meeting),
            ("8", "Text", missed),
            ("7", "Text", group),
            ("6", "Text", one),
            ("5", "RichText/CallLogPersonalAttendant", attendant),
        ]);
        let rows = call_records(&r, ME);
        // The Meet now alone and the attendant's log aren't rows.
        assert_eq!(
            rows.iter()
                .map(|r| r.message_id.as_str())
                .collect::<Vec<_>>(),
            ["9", "8", "7", "6"]
        );
        // A call in a chat is a group call, named by its chat; Teams
        // resolves its person to the log's target: you.
        assert!(rows[0].is_group);
        assert_eq!(rows[0].thread_id, "19:68dc@thread.v2");
        assert_eq!(rows[0].peer_mri, ME);
        assert_eq!(
            rows[0]
                .participants
                .iter()
                .map(|p| p.mri.as_str())
                .collect::<Vec<_>>(),
            [T3, T2]
        );
        // 3m 8.232s connected.
        assert_eq!(rows[0].duration_ms, 188_232);
        // A missed call in a chat (one other person, but a chat): a group
        // call; its person is the caller.
        assert!(rows[1].is_group);
        assert_eq!(
            (rows[1].peer_mri.as_str(), rows[1].peer_name.as_str()),
            (T3, "OST Test 3")
        );
        assert_eq!(rows[1].duration_ms, 0);
        // Bots aren't among the others; the person is whoever you called.
        assert_eq!(rows[2].participants.len(), 2);
        assert_eq!(rows[2].peer_mri, T3);
        // 1m 9.535s: Teams shows 1m 9s.
        assert_eq!(rows[2].duration_ms, 69_535);
        // A 1:1 call: its caller.
        assert!(!rows[3].is_group);
        assert_eq!(rows[3].peer_mri, T3);
        assert_eq!(rows[3].direction, "incoming");
    }

    #[test]
    fn phone_calls_are_named_by_their_number() {
        // ost-test1's two calls to a phone number of 2026-11-29, as the
        // service holds them: the target has no name; Teams lists
        // "+1 805-555-0100".
        let call = |id: &str, name: Option<&str>| {
            serde_json::json!({"startTime": "2026-11-30T00:52:04.0111302Z", "endTime": "2026-11-30T00:52:04.2703235Z",
                "callDirection": "outgoing", "callType": "twoParty", "callState": "failed", "connectTime": null,
                "originator": ME, "target": "4:+18055550100", "originatorParticipant": p(ME, Some("OST Test 1")),
                "targetParticipant": {"id": "4:+18055550100", "type": "default", "displayName": name, "tenantId": null},
                "participantList": null, "threadId": null, "callId": id, "userParticipantId": "u"})
        };
        let incoming = serde_json::json!({"startTime": "2026-11-29T23:25:12Z", "callDirection": "incoming", "callType": "twoParty",
            "callState": "accepted", "originator": "4:+442079460000", "target": ME,
            "originatorParticipant": p("4:+442079460000", Some("CONTOSO LTD")), "targetParticipant": p(ME, None), "callId": "c"});
        let rows = call_records(
            &reply(&[
                ("3", "Text", call("a", None)),
                ("2", "Text", call("b", Some("+18055550100"))),
                ("1", "Text", incoming),
            ]),
            ME,
        );
        assert_eq!(rows.len(), 3);
        for r in &rows[..2] {
            assert!(r.pstn && !r.is_group);
            assert_eq!(r.peer_mri, "4:+18055550100");
            assert_eq!(r.peer_name, "+1 805-555-0100");
            assert_eq!(r.duration_ms, 0);
        }
        // A caller's own name (caller ID) stays; an international number
        // isn't regrouped.
        assert!(rows[2].pstn);
        assert_eq!(rows[2].peer_name, "CONTOSO LTD");
        assert_eq!(rows[2].peer_number, "+442079460000");
        assert_eq!(rows[0].peer_number, "+1 805-555-0100");
        // A Teams user isn't a phone number.
        let one = serde_json::json!({"startTime": "2026-11-29T23:25:12Z", "callDirection": "incoming", "callType": "twoParty",
            "callState": "accepted", "originator": T3, "target": ME, "originatorParticipant": p(T3, Some("OST Test 3")), "callId": "d"});
        assert!(!call_records(&reply(&[("1", "Text", one)]), ME)[0].pstn);
    }

    #[test]
    fn removed_and_repeated_calls_are_dropped() {
        let log = |id: &str, deleted: bool| {
            serde_json::json!({"startTime": "2026-11-05T05:59:53Z", "callDirection": "incoming", "callType": "twoParty", "callState": "missed",
                "originator": T2, "target": ME, "originatorParticipant": p(T2, Some("OST Test 2")), "callId": id, "isDeleted": deleted})
        };
        let r = reply(&[
            ("3", "Text", log("a", true)),
            ("2", "Text", log("a", false)),
            ("1", "Text", log("b", false)),
            ("0", "Text", log("b", false)),
        ]);
        let rows = call_records(&r, ME);
        assert_eq!(
            rows.iter()
                .map(|r| r.message_id.as_str())
                .collect::<Vec<_>>(),
            ["1"]
        );
        // Screen sharing and call park pickups aren't calls in the list.
        let share = serde_json::json!({"startTime": "2026-11-05T05:59:53Z", "callDirection": "outgoing", "callType": "twoParty", "callState": "accepted",
            "originator": ME, "target": T2, "callId": "s", "sessionType": "ScreenSharing"});
        let park = serde_json::json!({"startTime": "2026-11-05T05:59:53Z", "callDirection": "outgoing", "callType": "twoParty", "callState": "accepted",
            "originator": ME, "target": "28:park", "targetParticipant": {"id": "28:park", "type": "callParkService"}, "callId": "p"});
        assert!(call_records(&reply(&[("1", "Text", share), ("2", "Text", park)]), ME).is_empty());
    }

    #[test]
    fn transferred_calls_name_who_transferred_them() {
        // OST Test 2 transferred OST Test 3's call to you (2026-11-17):
        // "Transferred by OST Test 2".
        let to_you = serde_json::json!({"startTime": "2026-11-17T21:05:00Z", "callDirection": "incoming", "callType": "twoParty", "callState": "accepted",
            "originator": T3, "target": ME, "originatorParticipant": p(T3, Some("OST Test 3")), "callId": "t1",
            "callAttributes": {"transferor": p(T2, None)}});
        // You transferred a call on (a transfer target): no transferor line.
        let by_you = serde_json::json!({"startTime": "2026-11-17T22:00:23Z", "callDirection": "outgoing", "callType": "multiParty", "callState": "accepted",
            "originator": ME, "target": T2, "callId": "t2",
            "transferInfo": {"transferor": p(ME, None), "transferTarget": p(T3, None), "parkType": "none"}});
        // A parked call: no transferor.
        let parked = serde_json::json!({"startTime": "2026-11-17T22:08:16Z", "callDirection": "outgoing", "callType": "twoParty", "callState": "accepted",
            "originator": ME, "target": T2, "callId": "t3", "transferInfo": {"transferor": p(T3, None), "parkType": "teamPark"}});
        let rows = call_records(
            &reply(&[
                ("3", "Text", to_you),
                ("2", "Text", by_you),
                ("1", "Text", parked),
            ]),
            ME,
        );
        assert_eq!(rows[0].transferor_mri, T2);
        assert!(rows[1].transferor_mri.is_empty());
        assert!(rows[2].transferor_mri.is_empty());
    }

    #[test]
    fn times_read_as_a_browser_does() {
        assert_eq!(
            call_time_ms("2026-11-27T12:31:39.3252979Z"),
            call_time_ms("2026-11-27T12:31:39.325Z")
        );
        assert!(call_time_ms("soon").is_none());
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod live_call_tests {
    use super::{live_call, thread_meeting};

    #[test]
    fn a_meeting_chats_meeting_is_read() {
        // As the OST calendar test meeting's thread has it.
        let meeting = r#"{"subject":"OST calendar test: created from OST","startTime":"2026-11-06T23:00:00Z","endTime":"2026-11-06T23:30:00Z","iCalUid":"0400","isCancelled":false,"organizerId":"4287","meetingJoinUrl":"https://teams.microsoft.com/l/meetup-join/19%3ameeting_Y%40thread.v2/0?context=x","meetingType":"Scheduled","coOrganizerIds":["9edc"]}"#;
        let m = thread_meeting(&serde_json::json!({ "meeting": meeting })).unwrap();
        assert_eq!(
            (m.co_organizer_ids.clone(), m.meeting_type.as_str()),
            (vec!["9edc".to_string()], "Scheduled")
        );
        assert_eq!(
            (m.subject.as_str(), m.ical_uid.as_str(), m.cancelled),
            ("OST calendar test: created from OST", "0400", false)
        );
        assert!(
            m.join_url
                .starts_with("https://teams.microsoft.com/l/meetup-join/")
        );
        // A group chat's Meet now "meeting" has a join link too; none at all: no meeting.
        assert!(thread_meeting(&serde_json::json!({ "topic": "x" })).is_none());
    }

    #[test]
    fn an_active_liveness_entry_is_a_call_going_on() {
        // As the group chat's thread had it during a Meet now call.
        let entry = r#"{"conversationUrl":"https://conv/x","conversationId":"f649","groupCallInitiator":"8:orgid:r","groupCallInitiatorDisplayName":"Randy Northrup","expiration":1794075286,"status":"Active","conversationType":"huddleGroupCall"}"#;
        let props: std::collections::HashMap<String, serde_json::Value> = [
            (
                "awareness_conversationLiveState:0".to_string(),
                serde_json::json!(entry),
            ),
            ("topic".to_string(), serde_json::json!("OST group test")),
        ]
        .into();
        let call = live_call(&props, 1_794_070_000).unwrap();
        assert_eq!(
            (
                call.call_id.as_str(),
                call.initiator_name.as_str(),
                call.conversation_type.as_str()
            ),
            ("f649", "Randy Northrup", "huddleGroupCall")
        );
        // Expired, or no longer active: no call.
        assert!(live_call(&props, 1_794_075_287).is_none());
        let ended: std::collections::HashMap<String, serde_json::Value> = [(
            "awareness_conversationLiveState:0".to_string(),
            serde_json::json!(entry.replace("Active", "Ended")),
        )]
        .into();
        assert!(live_call(&ended, 1_794_070_000).is_none());
        // A meeting's call names its code and passcode (meeting3 as
        // OST Test 1 saw it, 2026-11-17); a chat's call has none.
        assert!(call.meeting_data.is_none());
        let meeting = r#"{"conversationUrl":"https://api.flightproxy.teams.microsoft.com/api/v2/ep/conv-usea-02-prod-aks.conv.skype.com/conv/7ImO","conversationId":"59cb","groupCallInitiator":"8:orgid:9edc","expiration":1794992223,"status":"Active","conversationType":"scheduledMeeting","meetingData":{"meetingCode":"2994875690452594","passcode":"jp3nm7Cb"}}"#;
        let props: std::collections::HashMap<String, serde_json::Value> = [(
            "awareness_conversationLiveState:0".to_string(),
            serde_json::json!(meeting),
        )]
        .into();
        let call = live_call(&props, 1_794_990_000).unwrap();
        assert_eq!(
            call.meeting_data.unwrap()["meetingCode"],
            "2994875690452594"
        );
        assert!(call.conversation_url.contains("/conv/7ImO"));
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod list_preview_tests {
    use super::{ChatInfo, list_preview, listed_chats};

    #[test]
    fn deleted_preview_is_italic_without_a_sender() {
        let props = serde_json::json!({"deletetime": "123"});
        let preview = list_preview("Removed", "Text", Some(&props));
        assert_eq!(preview, ("This message was deleted".into(), true));
    }

    #[test]
    fn system_events_and_media_preview_as_teams() {
        // OST group test's last message: Polls added (a bot).
        let add_bot = "<addmember><eventtime>1</eventtime><initiator>8:orgid:a</initiator><target>28:d2d6f9b4</target></addmember>";
        assert_eq!(
            list_preview(add_bot, "ThreadActivity/AddMember", None),
            ("Bot added".into(), true)
        );
        let add_user =
            "<addmember><initiator>8:orgid:a</initiator><target>8:orgid:b</target></addmember>";
        assert_eq!(
            list_preview(add_user, "ThreadActivity/AddMember", None).0,
            "User added"
        );
        let joined =
            "<addmember><initiator>8:orgid:a</initiator><target>8:orgid:a</target></addmember>";
        assert_eq!(
            list_preview(joined, "ThreadActivity/AddMember", None).0,
            "User joined"
        );
        assert_eq!(
            list_preview("<img src=\"x\">", "RichText/Html", None).0,
            "Sent an image"
        );
        assert_eq!(
            list_preview("<p>Hi <b>there</b></p>", "RichText/Html", None),
            ("Hi there".into(), false)
        );
        let fwd = serde_json::json!({ "forwardTemplateId": "1" });
        assert_eq!(
            list_preview("", "RichText/Html", Some(&fwd)).0,
            "Forwarded a message"
        );
    }

    #[test]
    fn horizon_arrival_as_teams_reads_it() {
        assert_eq!(
            super::horizon_arrival("1795646436569;1795646436695;4248595710370111517"),
            1795646436569
        );
        assert_eq!(super::horizon_arrival("0;0;0"), 0);
        assert_eq!(super::horizon_arrival(" "), 0);
        assert_eq!(super::horizon_arrival("12;;3"), 0);
    }

    #[test]
    fn chats_are_listed_as_teams_lists_them() {
        let chat = |id: &str, name: &str| ChatInfo {
            id: id.into(),
            name: name.into(),
            ..Default::default()
        };
        let mut empty = chat("19:e@thread.v2", "OST empty chat test");
        empty.empty = true;
        let mut lobby = chat("19:meeting_l@thread.v2", "Lobby");
        lobby.unlisted = true;
        let mut hidden = chat("19:h@thread.v2", "Hidden");
        hidden.hidden = true;
        let listed = listed_chats(
            vec![
                chat("48:drafts", "OST Test 1"),
                chat("19:g@thread.v2", "OST group test"),
                chat("48:threads", "48:threads"),
                chat("19:c@thread.tacv2", "OST test channel"),
                empty,
                lobby,
                hidden,
                chat("48:notes", "OST Test 1"),
                chat("48:calllogs", "48:calllogs"),
            ],
            "OST Test 1",
        );
        let names: Vec<&str> = listed.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            ["OST Test 1 (You)", "OST group test", "OST empty chat test"]
        );
        assert_eq!(listed[0].id, "48:notes");
    }

    #[test]
    fn unnamed_group_chats_are_named_after_their_members_as_teams_does() {
        use super::{ChatPerson, generated_title};
        let p = |mri: &str, display: &str, given: &str, surname: &str| ChatPerson {
            mri: mri.into(),
            display: display.into(),
            given: given.into(),
            surname: surname.into(),
        };
        let me = "8:orgid:3";
        let ids = |n: usize| (1..=n).map(|i| format!("8:orgid:{i}")).collect::<Vec<_>>();
        // OST Test 3's chats with OST Test 1 and 2: their given names, as a list.
        let test = vec![
            p("8:orgid:1", "OST Test 1", "OST", "Test 1"),
            p("8:orgid:2", "OST Test 2", "OST", "Test 2"),
            p("8:orgid:3", "OST Test 3", "OST", "Test 3"),
        ];
        assert_eq!(generated_title(&ids(3), &test, me, ""), "OST and OST");
        assert_eq!(
            generated_title(&[me.to_string()], &test[2..], me, ""),
            "Just me"
        );
        assert_eq!(generated_title(&ids(3), &[], me, ""), "Unknown");
        // As many as fit in 24, then "+N" (one more than are left out).
        let long = vec![
            p("8:orgid:1", "Alexandra Smith", "Alexandra", "Smith"),
            p("8:orgid:2", "Bartholomew Jones", "Bartholomew", "Jones"),
            p("8:orgid:3", "Me", "", ""),
            p("8:orgid:4", "Christopher Lee", "Christopher", "Lee"),
        ];
        assert_eq!(
            generated_title(&ids(6), &long, me, ""),
            "Alexandra, Bartholomew, +4"
        );
        // All fit, but not as a list: the last one drops out.
        let pair = vec![
            p("8:orgid:1", "Maximiliana Ortiz", "Maximiliana", "Ortiz"),
            p("8:orgid:2", "Bartholomew Jones", "Bartholomew", "Jones"),
            p("8:orgid:3", "Me", "", ""),
        ];
        assert_eq!(generated_title(&ids(3), &pair, me, ""), "Bartholomew, +2");
        // Three short names fit as a list.
        let short = vec![
            p("8:orgid:1", "Ann Lee", "Ann", "Lee"),
            p("8:orgid:2", "Bo Kim", "Bo", "Kim"),
            p("8:orgid:3", "Me", "", ""),
            p("8:orgid:4", "Cy Young", "Cy", "Young"),
        ];
        assert_eq!(generated_title(&ids(4), &short, me, ""), "Ann, Bo, and Cy");
        // In the app language (Intl.ListFormat); "+N" stays as it is.
        assert_eq!(
            generated_title(&ids(4), &short, me, "de-de"),
            "Ann, Bo und Cy"
        );
        assert_eq!(generated_title(&ids(3), &test, me, "fr-fr"), "OST et OST");
        assert_eq!(
            generated_title(&ids(6), &long, me, "de-de"),
            "Alexandra, Bartholomew, +4"
        );
    }

    #[test]
    fn lists_in_the_app_language() {
        use crate::i18n::list_and;
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(list_and(&l(&["A", "B"]), ""), "A and B");
        assert_eq!(list_and(&l(&["A", "B", "C"]), "en-us"), "A, B, and C");
        assert_eq!(list_and(&l(&["A", "B", "C"]), "en-gb"), "A, B and C");
        assert_eq!(list_and(&l(&["A", "B", "C"]), "de-de"), "A, B und C");
        assert_eq!(list_and(&l(&["A", "B"]), "es-es"), "A y B");
        assert_eq!(list_and(&l(&["A", "B", "C"]), "ja-jp"), "A、B、C");
        assert_eq!(list_and(&l(&["A", "B", "C"]), "zh-tw"), "A、B和C");
        assert_eq!(list_and(&l(&["A", "B", "C"]), "ar-sa"), "A وB وC");
        assert_eq!(list_and(&l(&["A", "B", "C"]), "he-il"), "A, B ו-C");
        assert_eq!(list_and(&l(&["A", "B", "C"]), "sr-latn-rs"), "A, B i C");
    }

    // TASK-0890: Teams 26334.1703 leaves out a chat whose last message is
    // empty; a fresh Teams doesn't list the empty group chats Teams desktop
    // knows from their pushed AddMember (OST Test 2, 2026-12-18).
    #[test]
    fn a_chat_with_no_last_message_is_left_out_unless_its_newest_is_known() {
        use super::no_last_message;
        let chat = "19:00000000000000000000000000000041@thread.v2";
        // Empty, and nothing kept for it: left out.
        assert!(no_last_message(chat, false, false, false));
        // Its newest message kept (pushed, or the CSA delta's): listed.
        assert!(!no_last_message(chat, false, true, false));
        // A last message listed: listed.
        assert!(!no_last_message(chat, true, false, false));
        // Opened or made by you in this sign-in (a group chat just made with
        // nothing sent yet; one opened from search, people, a profile card or
        // a link): listed, as Teams lists a chat it fetched.
        assert!(!no_last_message(chat, false, false, true));
        // Teams' exceptions: your notes chat and "preview-" chats.
        assert!(!no_last_message("48:notes", false, false, false));
        assert!(!no_last_message(
            "19:preview-abc@thread.v2",
            false,
            false,
            false
        ));
    }

    // The chats you opened or made are this sign-in's: a sign-out (here on
    // this test's thread) starts with none.
    #[test]
    fn a_chat_opened_this_sign_in_is_listed_until_the_sign_in_ends() {
        let chat = "19:00000000000000000000000000000042@thread.v2";
        assert!(!super::opened_this_session(chat));
        super::note_chat_opened(chat);
        assert!(super::opened_this_session(chat));
        crate::auth::oauth::sign_out_on_this_thread();
        assert!(!super::opened_this_session(chat));
    }

    #[test]
    fn teams_leaves_out_lobby_breakout_and_left_chats() {
        use super::unlisted;
        let props = |v: serde_json::Value| {
            v.as_object()
                .unwrap()
                .clone()
                .into_iter()
                .collect::<std::collections::HashMap<_, _>>()
        };
        let group = props(
            serde_json::json!({"threadType": "chat", "productThreadType": "Chat", "lastjoinat": "1795446459494"}),
        );
        let meet_now = props(
            serde_json::json!({"threadType": "meeting", "meetingChatPolicy": "ChatEnabled", "lastjoinat": "1795446831604"}),
        );
        let breakout = props(
            serde_json::json!({"threadType": "meeting", "ongoingCallChatEnforcement": "true"}),
        );
        let lobby = props(
            serde_json::json!({"threadType": "meeting", "threadSubType": "LobbyChat", "meetingChatPolicy": "ChatEnabledAnonymousDisabled", "lastjoinat": "1795144247449", "lastleaveat": "1795144349966"}),
        );
        // OST Test 3's room camera meeting: joined, then left.
        let left = props(
            serde_json::json!({"threadType": "meeting", "meetingChatPolicy": "ChatEnabled", "lastjoinat": "1795224007677", "lastleaveat": "1795230311398"}),
        );
        let back = props(
            serde_json::json!({"threadType": "chat", "lastjoinat": "1795230311399", "lastleaveat": "1795230311398"}),
        );
        // OST TEST 348 invite: ost-test1 was added, then left.
        let left_group = props(
            serde_json::json!({"threadType": "chat", "productThreadType": "Chat", "lastjoinat": "1795779453930", "lastleaveat": "1795783909711"}),
        );
        assert!(!unlisted(&left_group, false, false, false));
        // An empty group chat and an empty Meet now chat are listed, and so
        // is a chat you were added to (no `interest`) or came back to.
        assert!(!unlisted(&group, true, false, false));
        assert!(!unlisted(&meet_now, true, false, false));
        assert!(!unlisted(&group, false, false, false));
        assert!(!unlisted(&back, false, false, false));
        // An empty one-on-one, a breakout room, a lobby and a left chat aren't.
        assert!(unlisted(&group, true, true, false));
        assert!(unlisted(&breakout, false, false, false));
        assert!(unlisted(&lobby, false, false, false));
        assert!(unlisted(&left, false, false, false));
        // OST Test 2's "Event group: Quarterly all-hands": a town hall's
        // backroom, no chat policy either (its thread as the chat service
        // lists it, 2026-12-07), listed by Teams (GitHub #283).
        let event_group = props(
            serde_json::json!({"threadType": "meeting", "productThreadType": "Meeting", "topic": "Quarterly all-hands", "lastjoinat": "1795637294712", "ongoingCallChatEnforcement": "false"}),
        );
        assert!(!unlisted(&event_group, false, false, true));
        assert!(unlisted(&event_group, false, false, false));
    }
}

#[cfg(test)]
#[path = "chat_direct_titles_tests.rs"]
mod direct_titles_tests;
#[cfg(test)]
#[path = "chat_net_tests.rs"]
mod net_tests;

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod retention_tests {
    use super::retention_horizon;
    use serde_json::json;

    #[test]
    fn retention_horizon_reads_teams_forms() {
        assert_eq!(
            retention_horizon(&json!("1733700000000")),
            1_733_700_000_000
        );
        assert_eq!(
            retention_horizon(&json!(1_733_700_000_000_i64)),
            1_733_700_000_000
        );
        // Teams' `S`: anything not a finite number above 0 is no horizon.
        for v in [
            json!("0"),
            json!(0),
            json!(""),
            json!("x"),
            json!(null),
            json!(-5),
        ] {
            assert_eq!(retention_horizon(&v), 0, "{v}");
        }
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod typing_tests {
    #[test]
    fn typing_body_is_teams_own() {
        assert_eq!(
            super::typing_body(),
            serde_json::json!({"content": "", "contenttype": "Application/Message", "messagetype": "Control/Typing"})
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod header_flag_tests {
    use serde_json::json;

    #[test]
    fn flags_read_as_teams_reads_them() {
        assert!(super::truthy_prop(&json!(true)));
        assert!(super::truthy_prop(&json!("True")));
        assert!(!super::truthy_prop(&json!("false")));
        assert!(!super::truthy_prop(&json!(null)));
        assert!(!super::truthy_prop(&json!(1)));
    }

    // TASK-0894: a meeting chat's isLiveChatEnabled as Teams reads it (true,
    // 1, or "true", "on" or "1" in any case); live chat keeps a join from
    // waking the chat.
    #[test]
    fn live_chat_reads_as_teams_reads_it() {
        for on in [
            json!(true),
            json!(1),
            json!(1.0),
            json!("TRUE"),
            json!("On"),
            json!("1"),
        ] {
            assert!(super::live_chat_on(&on), "{on}");
        }
        for off in [
            json!(false),
            json!(0),
            json!(2),
            json!("false"),
            json!("yes"),
            json!(""),
            json!(null),
            json!([true]),
        ] {
            assert!(!super::live_chat_on(&off), "{off}");
        }
    }
}

#[cfg(test)]
#[path = "chat_call_log_tests.rs"]
mod call_log_edge_tests;
