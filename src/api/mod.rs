// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! API client module for Microsoft Teams

pub mod active_calls;
pub mod activity;
pub mod app_bar;
pub mod app_caching;
pub mod app_details;
pub mod app_host;
pub mod app_notifications;
pub mod app_places;
pub mod attendance;
pub mod autosuggest;
pub mod better_together;
pub mod biometric;
pub mod blurhash;
pub mod bot_invoke;
pub mod breakout_rooms;
pub mod calendar;
pub mod call_delegation;
pub mod call_forwarding;
pub mod channel_meetings;
pub mod channel_upload;
pub mod channels;
mod chat;
pub mod chat_notes;
pub mod chat_shared;
pub(crate) mod chat_sync;
pub mod client;
pub mod cloud_attach;
pub mod compose_apps;
pub mod compose_blocks;
pub mod compose_copilot;
pub mod contacts;
pub mod copy_jobs;
pub mod create_files;
pub mod custom_emoji;
pub mod ddv;
pub mod devices;
pub mod directory;
pub mod discover;
pub mod disk_cache;
pub mod downloads;
pub mod drafts;
pub mod drive;
pub mod drive_speed;
pub mod ecs;
pub mod editor;
pub mod emoticons;
pub mod engagement;
pub mod event_form;
pub mod event_highlights;
pub mod events;
pub mod events_tz;
pub mod files;
pub mod find;
pub mod folders;
pub mod funstuff;
pub mod harness_guard;
pub mod hubble;
pub mod immersive;
pub mod item_details;
pub mod knowledge_agent;
pub mod link_unfurl;
pub mod list_rows;
pub mod live_share;
pub mod loop_page;
pub mod manage_apps;
mod me;
pub mod meeting_branding;
pub mod meeting_copilot;
pub mod meeting_notes;
pub mod meeting_options;
pub mod meeting_wake;
pub mod messages;
pub mod missing;
pub mod msgactions;
pub mod office_open;
pub mod outbox;
pub mod personal_files;
pub mod personal_settings;
pub mod places;
pub mod playlists;
pub mod podcast;
pub mod preferences;
pub mod premium;
pub mod presence;
pub mod profile;
pub mod project_agent;
pub mod quick_access;
pub mod quick_views;
pub mod quiet_chats;
pub mod reader_text;
pub mod recaps;
pub mod recent_files;
pub mod recommended;
pub mod regional;
pub mod rename_suggestions;
pub mod room_remote;
pub mod rooms;
pub mod scheduled;
pub mod search;
pub mod shared_files;
pub mod sharing;
pub mod smart_replies;
pub mod store;
pub mod store_content;
pub mod style_my_room;
pub mod tab_add;
pub mod tabs;
pub mod team_create;
pub mod teams;
pub mod teams_strings;
pub mod tfl_people;
pub mod thread_read;
pub mod translation;
pub mod updates;
pub mod url_preview;
pub mod user_props;
pub mod versions;
pub mod video_clips;
pub mod voicemail;
pub mod zip_download;

use anyhow::Result;

// Re-export data types for TUI integration
pub use chat::{
    ChatInfo, ChatRefused, MeetingChatCard, MessageInfo, RsvpMode, RsvpSettings, bot_chat,
    cfet_threads, is_chat_refused, known_one_on_one_thread, meeting_chat_card,
    meeting_chat_card_json, meeting_chat_muted_in, note_chat_opened, rsvp_mode, rsvp_settings,
    rsvp_settings_changed_since_list, rsvp_settings_json, set_messaging_disabled,
};
pub use chat_sync::{
    Community, chat_recovered, community_link, community_link_text, community_unfollow_or_leave,
    engage_communities, known_communities, mark_community_read, new_chats_after_loss,
};
pub use me::UserInfo;
pub use presence::PresenceInfo;
pub use teams::TeamInfo;

// Re-export ChannelInfo for use in TUI sidebar (currently consumed
// only through TeamInfo.channels, but kept public for future callers).
#[allow(unused_imports)]
pub use teams::ChannelInfo;

// Re-export data-returning functions for TUI integration
pub use chat::{
    CallParticipant, CallRecord, CallVoicemail, LiveCall, MeetingChatSettings, Member,
    ThreadMeeting, call_history, call_history_service, call_time_ms, chat_meeting, chat_members,
    chat_names_left, create_group_chat, ensure_one_on_one_chat, ensure_unique_chat,
    forget_kept_names, known_member_ids, list_chats_data, listed_chats,
    meeting_chat_muted_by_default, meeting_chat_setting, meeting_chat_settings, notes_name,
    on_thread_picture_changed, read_messages_data, remove_call, report_call, row_preview,
    send_html_with_client, send_message_with_client, send_typing, set_meeting_chat_settings,
    start_external_chat, strip_html, thread_live_call, thread_meeting, thread_member_ids,
    thread_picture, user_display_name,
};
pub use me::whoami_data;
pub use presence::get_presence_data;
pub use teams::{list_teams_data, tui_teams};

/// JavaScript's `encodeURIComponent`, for one URL path segment taken from
/// data (a conversation, thread, message, tab or app id). Keeps ASCII
/// alphanumerics and `-_.!~*'()`, and writes every other byte of the UTF-8
/// form as `%XX` (uppercase hex), so `/`, `?`, `#`, `:` and `@` can't change
/// which resource a request hits. `.` is kept, so `..` stays `..`; callers
/// put ids into a path, never a bare `..`.
pub fn path_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The value of attribute `name` in one tag (`<img ...>`, `<a ...>`), as
/// written, or None. Attributes are read in order and matched by their
/// whole name (without case), so `data-src` never answers for `src`, nor
/// `alt="x src=y"`'s text; only a `name=value` pair counts.
pub fn tag_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let b = tag.as_bytes();
    let mut i = 0;
    if b.first() == Some(&b'<') {
        i = 1;
        while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' && b[i] != b'/' {
            i += 1;
        }
    }
    while i < b.len() {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        if i >= b.len() || b[i] == b'>' {
            return None;
        }
        let start = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let n = &tag[start..i];
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if b.get(i) != Some(&b'=') {
            if i == start {
                i += 1;
            }
            continue;
        }
        i += 1;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let value = match b.get(i) {
            Some(&q) if q == b'"' || q == b'\'' => {
                let end = tag[i + 1..]
                    .find(q as char)
                    .map_or(tag.len(), |e| i + 1 + e);
                let v = &tag[i + 1..end];
                i = (end + 1).min(tag.len());
                v
            }
            _ => {
                let vs = i;
                while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' {
                    i += 1;
                }
                &tag[vs..i]
            }
        };
        if n.eq_ignore_ascii_case(name) {
            return Some(value);
        }
    }
    None
}

/// A remote https picture address QML may load as it is: on a host
/// `host_ok` accepts, with no user info, port, backslash, whitespace or
/// control character, and written out again as parsed. The check here
/// parses as browsers do (WHATWG), but QML's Image and text documents load
/// through Qt's QUrl, which reads some addresses differently: in
/// `https://allowed\@other/x.gif` this check sees `allowed` and Qt fetches
/// `other`. Without those characters both read one host.
pub fn qt_picture_url(url: &str, host_ok: impl Fn(&str) -> bool) -> Option<String> {
    let raw = url.trim();
    if raw
        .chars()
        .any(|c| c == '\\' || c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let u = url::Url::parse(raw).ok()?;
    (u.scheme() == "https"
        && u.username().is_empty()
        && u.password().is_none()
        && u.port().is_none()
        && u.host_str().is_some_and(host_ok))
    .then(|| u.to_string())
}

/// List recent chats (native Teams API)
pub async fn list_chats(limit: usize) -> Result<()> {
    chat::list_chats(limit).await
}

/// Read messages from a chat (native Teams API)
pub async fn read_messages(chat_id: &str, limit: usize) -> Result<()> {
    chat::read_messages(chat_id, limit).await
}

/// Send a message to a chat (native Teams API)
pub async fn send_message(to: &str, message: &str) -> Result<()> {
    chat::send_message(to, message).await
}

/// Find or start the 1:1 chat with someone and print its id (native Teams API)
pub async fn chat_with(who: &str) -> Result<()> {
    chat::chat_with(who).await
}

/// Get current presence status
pub async fn get_presence() -> Result<()> {
    presence::get_presence().await
}

/// Set presence status
pub async fn set_presence(status: &str) -> Result<()> {
    presence::set_presence(status).await
}

/// Show current user info
pub async fn whoami() -> Result<()> {
    me::whoami().await
}

/// List joined teams and their channels
pub async fn list_teams() -> Result<()> {
    teams::list_teams().await
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod path_segment_tests {
    use super::path_segment;

    #[test]
    fn encodes_like_encode_uri_component() {
        assert_eq!(path_segment("19:abc@thread.v2"), "19%3Aabc%40thread.v2");
        assert_eq!(path_segment("a/b?c#d"), "a%2Fb%3Fc%23d");
        assert_eq!(path_segment("a b+c%"), "a%20b%2Bc%25");
        assert_eq!(path_segment("-_.!~*'()"), "-_.!~*'()");
        assert_eq!(path_segment("1700000000000"), "1700000000000");
        // `.` is unreserved, so a bare `..` passes through unchanged.
        assert_eq!(path_segment(".."), "..");
        // Non-ASCII: each UTF-8 byte as %XX.
        assert_eq!(path_segment("é"), "%C3%A9");
        assert_eq!(path_segment("日"), "%E6%97%A5");
        assert_eq!(path_segment(""), "");
    }
}

#[cfg(test)]
#[path = "mod_net_tests.rs"]
mod net_tests;

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tag_attr_tests {
    use super::tag_attr;

    #[test]
    fn an_attribute_is_read_by_its_whole_name() {
        let tag = r#"<img data-src="https://a.example/x" src="data:image/png;base64,AA==" alt="x src=y" data-href='https://b.example'>"#;
        assert_eq!(tag_attr(tag, "src"), Some("data:image/png;base64,AA=="));
        assert_eq!(tag_attr(tag, "data-src"), Some("https://a.example/x"));
        assert_eq!(tag_attr(tag, "alt"), Some("x src=y"));
        assert_eq!(tag_attr(tag, "href"), None);
        assert_eq!(tag_attr(r#"<img data-src="x""#, "src"), None);
        assert_eq!(
            tag_attr("<a HREF=https://c.example/ title=t>", "href"),
            Some("https://c.example/")
        );
        assert_eq!(tag_attr(r#"<img src = "é.png">"#, "src"), Some("é.png"));
        assert_eq!(tag_attr("<input disabled src=x>", "disabled"), None);
        assert_eq!(
            tag_attr(r#"<img src="unterminated"#, "src"),
            Some("unterminated")
        );
        assert_eq!(tag_attr("", "src"), None);
    }
}

#[cfg(test)]
#[path = "mod_tag_attr_tests.rs"]
mod tag_attr_edge_tests;
