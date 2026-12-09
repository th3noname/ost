//! Pure mapping from engine data (`teams_cli::api::*`) to `crate::model`.
//! No I/O here, so everything is unit-testable.

use std::collections::{HashMap, HashSet};

use teams_cli::api::activity::ActivityItem as EngineActivity;
use teams_cli::api::calendar::CalendarEvent as EngineEvent;
use teams_cli::api::messages::MessageView;
use teams_cli::api::presence::UserPresence;
use teams_cli::api::teams::ListTeam;
use teams_cli::api::ChatInfo;

use crate::model::*;

/// An ISO-8601 / RFC 3339 time as milliseconds since the epoch (0 if unreadable).
pub fn time_ms(s: &str) -> i64 {
    teams_cli::api::calendar::event_instant(s)
        .map(teams_cli::clock::millis)
        .unwrap_or(0)
}

/// Shortens an error for the status bar: its first line, at most 240 chars.
pub fn short_error(e: &anyhow::Error) -> String {
    let full = format!("{e:#}");
    let line = full.lines().next().unwrap_or_default();
    if line.chars().count() > 240 {
        let cut: String = line.chars().take(240).collect();
        format!("{cut}…")
    } else {
        line.to_string()
    }
}

/// `"<what>: <detail>"`, the text of `Event::Error`.
pub fn error_text(what: &str, e: &anyhow::Error) -> String {
    format!("{what}: {}", short_error(e))
}

// ---------------------------------------------------------------- presence

pub fn availability_of(s: &str) -> Availability {
    match s {
        "Available" | "AvailableIdle" => Availability::Available,
        "Busy" | "BusyIdle" => Availability::Busy,
        "DoNotDisturb" | "Focusing" => Availability::DoNotDisturb,
        "BeRightBack" => Availability::BeRightBack,
        "Away" | "Idle" => Availability::Away,
        _ => Availability::Offline,
    }
}

/// The wire name `force_availability` takes.
pub fn availability_wire(a: Availability) -> &'static str {
    match a {
        Availability::Available => "Available",
        Availability::Busy => "Busy",
        Availability::DoNotDisturb => "DoNotDisturb",
        Availability::BeRightBack => "BeRightBack",
        Availability::Away => "Away",
        Availability::Offline => "Offline",
    }
}

pub fn presence_of(p: &UserPresence) -> Presence {
    let nonempty = |s: &str| (!s.is_empty()).then(|| s.to_string());
    // The activity only matters when it says more than the availability.
    let activity = nonempty(&p.activity).filter(|a| {
        !matches!(
            a.as_str(),
            "Available" | "Away" | "Offline" | "Busy" | "DoNotDisturb" | "BeRightBack" | "OffWork" | "PresenceUnknown"
        )
    });
    Presence {
        availability: availability_of(&p.availability),
        activity,
        note: nonempty(&p.note_text),
        out_of_office: p.out_of_office,
    }
}

// ------------------------------------------------------------------- chats

/// The other person of a 1:1 chat whose id names both (`19:{a}_{b}@unq.gbl.spaces`).
pub fn peer_from_id(chat_id: &str, me: &str) -> Option<Mri> {
    let members = teams_cli::api::messages::one_on_one_members(chat_id)?;
    members.into_iter().find(|m| !m.eq_ignore_ascii_case(me))
}

pub fn chat_from_info(c: &ChatInfo, me: &str, favorites: &HashSet<String>) -> Chat {
    let peer = if c.is_group {
        None
    } else {
        c.peer.clone().filter(|p| !p.is_empty()).or_else(|| peer_from_id(&c.id, me))
    };
    Chat {
        id: c.id.clone(),
        name: c.name.clone(),
        is_group: c.is_group,
        member_count: (c.is_group && !c.member_names.is_empty()).then(|| c.member_names.len() + 1),
        peer,
        preview: c.last_message_preview.clone().filter(|p| !p.is_empty()),
        preview_sender: c.last_message_sender.clone().filter(|p| !p.is_empty()),
        preview_system: c.last_message_system,
        activity_ms: c.activity_ms,
        unread: c.unread,
        muted: c.muted,
        pinned: favorites.contains(&c.id),
        live_call: c.live_call.is_some(),
    }
}

/// The chat list as the UI shows it: Teams' own filter (`listed_chats`),
/// newest activity first, your notes chat on top of its pinned peers.
pub fn chats_from_info(list: Vec<ChatInfo>, me: &str, my_name: &str, favorites: &HashSet<String>) -> Vec<Chat> {
    let mut chats: Vec<Chat> = teams_cli::api::listed_chats(list, my_name)
        .iter()
        .map(|c| chat_from_info(c, me, favorites))
        .collect();
    chats.sort_by(|a, b| b.activity_ms.cmp(&a.activity_ms));
    chats
}

// ------------------------------------------------------------------- teams

pub fn layout_of(s: &str) -> ChannelLayout {
    if s.eq_ignore_ascii_case("Conversational") { ChannelLayout::Threads } else { ChannelLayout::Posts }
}

pub fn team_from_list(t: &ListTeam) -> Team {
    Team {
        id: t.id.clone(),
        name: t.name.clone(),
        pinned: t.favorite,
        channels: t
            .channels
            .iter()
            .filter(|c| c.shown && !c.archived)
            .map(|c| Channel {
                id: c.id.clone(),
                team_id: t.id.clone(),
                name: c.name.clone(),
                unread: c.unread,
                muted: c.muted,
                // Teams has no per-channel pin; "shown" is the favourite.
                pinned: false,
                private: c.channel_type == 1,
                layout: layout_of(&c.layout),
            })
            .collect(),
    }
}

pub fn teams_from_list(list: &[ListTeam]) -> Vec<Team> {
    list.iter().filter(|t| !t.archived).map(team_from_list).collect()
}

// ---------------------------------------------------------------- messages

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The text of a call row when the engine left it empty.
fn call_text(v: &MessageView) -> String {
    let secs = v.call_seconds as i64;
    match v.call_state.as_str() {
        "missed" => "Verpasster Anruf".to_string(),
        "ended" if secs > 0 => {
            let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
            let d = if h > 0 { format!("{h} h {m} min") } else if m > 0 { format!("{m} min {s} s") } else { format!("{s} s") };
            format!("Anruf beendet ({d})")
        }
        "ended" => "Anruf beendet".to_string(),
        _ => "Anruf gestartet".to_string(),
    }
}

pub fn message_from_view(conv: &str, v: &MessageView) -> Message {
    let call = v.kind == "call";
    let system = v.kind == "event" || call;
    let mut text = v.text.clone();
    let mut html = v.html.clone();
    if call && text.is_empty() {
        text = call_text(v);
        if html.is_empty() {
            html = format!("<p>{}</p>", escape_html(&text));
        }
    }
    if v.deleted {
        html.clear();
    }
    let cards: Vec<CardJson> = if v.deleted {
        Vec::new()
    } else {
        v.cards.iter().map(|c| CardJson { content_type: c.content_type.clone(), content: c.content.clone() }).collect()
    };
    // A message that is only cards: its text is the card's first line.
    if !cards.is_empty() && matches!(text.as_str(), "" | "Sent a card") {
        text = crate::ui::cards::preview(&cards);
    }
    let attachments: Vec<Attachment> = v
        .files
        .iter()
        .map(|f| Attachment {
            name: f.name.clone(),
            url: [&f.share_url, &f.object_url].into_iter().find(|u| !u.is_empty()).cloned(),
        })
        .collect();
    let root_id = (!v.root_id.is_empty() && v.root_id != v.id).then(|| v.root_id.clone());
    Message {
        id: v.id.clone(),
        conv: conv.to_string(),
        sender: v.sender.clone(),
        sender_mri: v.sender_mri.clone(),
        mine: v.mine,
        time_ms: time_ms(&v.time),
        html,
        text,
        system,
        edited: v.edited,
        deleted: v.deleted,
        importance_high: matches!(v.importance.to_ascii_lowercase().as_str(), "high" | "urgent"),
        mentions_me: v.mentions_me,
        reactions: v
            .reactions
            .iter()
            .map(|r| Reaction { key: r.key.clone(), emoji: r.emoji.clone(), count: r.count as u32, mine: r.mine })
            .collect(),
        attachments,
        subject: (!v.subject.is_empty()).then(|| v.subject.clone()),
        root_id,
        reply_count: 0,
        send_state: match v.send_state.as_str() {
            "sending" | "retrying" => SendState::Sending,
            "failed" => SendState::Failed,
            _ => SendState::Sent,
        },
        cards,
    }
}

/// A page of messages (oldest first) with channel reply counts filled in and
/// the id of the "Last read" message, if the page has one.
pub fn messages_from_views(conv: &str, views: &[MessageView]) -> (Vec<Message>, Option<String>) {
    let mut messages: Vec<Message> = views.iter().map(|v| message_from_view(conv, v)).collect();
    let mut replies: HashMap<&str, u32> = HashMap::new();
    for m in &messages {
        if let Some(root) = &m.root_id {
            *replies.entry(root.as_str()).or_default() += 1;
        }
    }
    let counts: Vec<u32> = messages
        .iter()
        .map(|m| if m.root_id.is_none() { replies.get(m.id.as_str()).copied().unwrap_or(0) } else { 0 })
        .collect();
    for (m, n) in messages.iter_mut().zip(counts) {
        m.reply_count = n;
    }
    let first_unread = views.iter().find(|v| v.first_unread).map(|v| v.id.clone());
    (messages, first_unread)
}

// ---------------------------------------------------------------- activity

pub fn activity_kind(kind: &str) -> ActivityKind {
    match kind {
        "mention" | "tagMention" => ActivityKind::Mention,
        "reply" => ActivityKind::Reply,
        "reaction" => ActivityKind::Reaction,
        "missedCall" | "voicemail" => ActivityKind::MissedCall,
        "addedToTeam" | "teamShare" => ActivityKind::AddedToTeam,
        _ => ActivityKind::Other,
    }
}

/// `19:abc@thread.tacv2;messageid=1` -> `19:abc@thread.tacv2`.
pub fn conversation_base(id: &str) -> &str {
    id.split(";messageid=").next().unwrap_or(id)
}

/// The pane an activity item or a push opens. `team_of` maps a channel id to
/// its team (from the last team list).
pub fn target_pane(thread_id: &str, reply_chain: &str, team_of: &HashMap<String, String>) -> Option<PaneItem> {
    let base = conversation_base(thread_id);
    if base.is_empty() {
        return None;
    }
    let known_team = team_of.get(base);
    if known_team.is_some() || base.ends_with("@thread.tacv2") {
        Some(PaneItem::Channel {
            team: known_team.cloned().unwrap_or_default(),
            channel: base.to_string(),
            thread: (!reply_chain.is_empty()).then(|| reply_chain.to_string()),
        })
    } else {
        Some(PaneItem::Chat(base.to_string()))
    }
}

pub fn activity_from_engine(a: &EngineActivity, team_of: &HashMap<String, String>) -> ActivityItem {
    let context = match (a.context.is_empty(), a.channel.is_empty()) {
        (false, false) => format!("{} › {}", a.context, a.channel),
        (true, false) => a.channel.clone(),
        _ => a.context.clone(),
    };
    let kind = activity_kind(&a.kind);
    let who = if a.actor_name.is_empty() { "Jemand" } else { a.actor_name.as_str() };
    // The engine words titles in English (its UI language); the app is German.
    let title = match a.kind.as_str() {
        "reaction" => format!("{who} hat reagiert"),
        "mention" => format!("{who} hat dich erwähnt"),
        "reply" => format!("{who} hat geantwortet"),
        "missedCall" => format!("Verpasster Anruf von {who}"),
        "voicemail" => format!("Sprachnachricht von {who}"),
        _ => a.title.clone(),
    };
    let preview = match kind {
        ActivityKind::Reaction => match (a.emoji.is_empty(), a.preview.is_empty()) {
            (false, false) => format!("{} auf: {}", a.emoji, preview_text(&a.preview)),
            (false, true) => a.emoji.clone(),
            (true, false) => format!("auf: {}", preview_text(&a.preview)),
            (true, true) => String::new(),
        },
        _ if a.deleted => "Diese Nachricht wurde gelöscht.".to_string(),
        _ => preview_text(&a.preview),
    };
    let context = match context.as_str() {
        "In chat with you" => "Chat mit dir".to_string(),
        "OST call" => "Anruf".to_string(),
        c => match c.strip_prefix("Chat with ") {
            Some(n) => format!("Chat mit {n}"),
            None => context,
        },
    };
    ActivityItem {
        id: a.id.clone(),
        kind,
        title,
        preview,
        context,
        actor: a.actor_name.clone(),
        time_ms: time_ms(&a.time),
        unread: a.unread,
        target: target_pane(&a.thread_id, &a.reply_chain, team_of),
    }
}

// ---------------------------------------------------------------- calendar

pub fn rsvp_of(s: &str) -> Rsvp {
    match s {
        "accepted" => Rsvp::Accepted,
        "tentativelyAccepted" => Rsvp::Tentative,
        "declined" => Rsvp::Declined,
        "organizer" => Rsvp::Organizer,
        _ => Rsvp::None,
    }
}

/// The answer word `calendar::respond` takes.
pub fn rsvp_wire(r: Rsvp) -> Option<&'static str> {
    match r {
        Rsvp::Accepted => Some("Accept"),
        Rsvp::Tentative => Some("Tentative"),
        Rsvp::Declined => Some("Decline"),
        Rsvp::None | Rsvp::Organizer => None,
    }
}

pub fn show_as_of(s: &str) -> ShowAs {
    match s {
        "free" => ShowAs::Free,
        "tentative" => ShowAs::Tentative,
        "oof" => ShowAs::OutOfOffice,
        "workingElsewhere" => ShowAs::WorkingElsewhere,
        _ => ShowAs::Busy,
    }
}

pub fn calendar_event(e: &EngineEvent, now_ms: i64) -> CalendarEvent {
    let (start_ms, end_ms) = (time_ms(&e.start_utc), time_ms(&e.end_utc));
    let join_url = e.join_url.clone().filter(|u| !u.is_empty());
    let online = e.is_online_meeting || join_url.is_some();
    CalendarEvent {
        id: e.id.clone(),
        subject: e.subject.clone(),
        start_ms,
        end_ms,
        all_day: e.is_all_day,
        location: (!e.location.is_empty()).then(|| e.location.clone()),
        organizer: e.organizer.clone(),
        join_url,
        rsvp: if e.is_organizer { Rsvp::Organizer } else { rsvp_of(&e.response) },
        show_as: show_as_of(&e.show_as),
        cancelled: e.is_cancelled,
        live: online && !e.is_cancelled && !e.is_all_day && start_ms <= now_ms && now_ms < end_ms,
    }
}

/// Graph wants `YYYY-MM-DDTHH:MM:SSZ`.
pub fn graph_time(ms: i64) -> String {
    teams_cli::clock::from_ms(ms)
        .map(|t| teams_cli::clock::format(t, "%Y-%m-%dT%H:%M:%SZ"))
        .unwrap_or_default()
}

// -------------------------------------------------------------------- push

/// The notification text of a pushed message: one line, at most 160 chars.
pub fn preview_text(text: &str) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 160 {
        let cut: String = one.chars().take(160).collect();
        format!("{cut}…")
    } else {
        one
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use teams_cli::api::calendar::CalendarEvent as Ev;
    use teams_cli::api::messages::Reaction as ER;
    use teams_cli::api::teams::ListChannel;

    #[test]
    fn times_parse_with_and_without_zone() {
        assert_eq!(time_ms("2026-01-02T03:04:05Z"), 1_767_323_045_000);
        assert_eq!(time_ms("2026-01-02T03:04:05.250Z"), 1_767_323_045_250);
        assert_eq!(time_ms("garbage"), 0);
        assert_eq!(graph_time(1_767_323_045_000), "2026-01-02T03:04:05Z");
    }

    #[test]
    fn presence_words() {
        assert_eq!(availability_of("BusyIdle"), Availability::Busy);
        assert_eq!(availability_of("PresenceUnknown"), Availability::Offline);
        assert_eq!(availability_of("DoNotDisturb"), Availability::DoNotDisturb);
        assert_eq!(availability_wire(Availability::BeRightBack), "BeRightBack");
    }

    #[test]
    fn one_on_one_peer_comes_from_the_id() {
        let me = "8:orgid:11111111-1111-1111-1111-111111111111";
        let id = "19:11111111-1111-1111-1111-111111111111_22222222-2222-2222-2222-222222222222@unq.gbl.spaces";
        assert_eq!(peer_from_id(id, me).as_deref(), Some("8:orgid:22222222-2222-2222-2222-222222222222"));
        assert_eq!(peer_from_id("19:abc@thread.v2", me), None);
    }

    #[test]
    fn chats_map_and_pin() {
        let me = "8:orgid:11111111-1111-1111-1111-111111111111";
        let id = "19:11111111-1111-1111-1111-111111111111_22222222-2222-2222-2222-222222222222@unq.gbl.spaces";
        let c = ChatInfo {
            id: id.into(),
            name: "Ada".into(),
            last_message_preview: Some("hi".into()),
            last_message_sender: Some("Ada".into()),
            unread: true,
            activity_ms: 42,
            ..Default::default()
        };
        let favs: HashSet<String> = [id.to_string()].into();
        let m = chat_from_info(&c, me, &favs);
        assert!(m.pinned && m.unread && !m.is_group);
        assert_eq!(m.peer.as_deref(), Some("8:orgid:22222222-2222-2222-2222-222222222222"));
        assert_eq!(m.preview.as_deref(), Some("hi"));
        let g = ChatInfo { id: "19:x@thread.v2".into(), is_group: true, ..Default::default() };
        assert_eq!(chat_from_info(&g, me, &HashSet::new()).peer, None);
    }

    #[test]
    fn teams_hide_unshown_channels() {
        let t = ListTeam {
            id: "g1".into(),
            name: "Team".into(),
            favorite: true,
            channels: vec![
                ListChannel { id: "c1".into(), name: "General".into(), shown: true, unread: true, layout: "Conversational".into(), ..Default::default() },
                ListChannel { id: "c2".into(), name: "Hidden".into(), shown: false, ..Default::default() },
                ListChannel { id: "c3".into(), name: "Priv".into(), shown: true, channel_type: 1, layout: "PostReply".into(), ..Default::default() },
            ],
            ..Default::default()
        };
        let m = team_from_list(&t);
        assert!(m.pinned);
        assert_eq!(m.channels.len(), 2);
        assert_eq!(m.channels[0].layout, ChannelLayout::Threads);
        assert!(m.channels[0].unread && m.channels[0].team_id == "g1");
        assert!(m.channels[1].private && m.channels[1].layout == ChannelLayout::Posts);
    }

    fn view(id: &str, root: &str) -> MessageView {
        MessageView {
            id: id.into(),
            kind: "message".into(),
            sender: "Ada".into(),
            sender_mri: "8:orgid:x".into(),
            time: "2026-01-02T03:04:05Z".into(),
            html: "<p>hi</p>".into(),
            text: "hi".into(),
            root_id: root.into(),
            ..Default::default()
        }
    }

    #[test]
    fn channel_replies_and_counts() {
        let mut first = view("1", "1");
        first.subject = "Betreff".into();
        first.first_unread = false;
        let mut r2 = view("2", "1");
        r2.first_unread = true;
        let r3 = view("3", "1");
        let other = view("4", "4");
        let (msgs, fu) = messages_from_views("c", &[first, r2, r3, other]);
        assert_eq!(msgs[0].root_id, None);
        assert_eq!(msgs[0].reply_count, 2);
        assert_eq!(msgs[0].subject.as_deref(), Some("Betreff"));
        assert_eq!(msgs[1].root_id.as_deref(), Some("1"));
        assert_eq!(msgs[3].reply_count, 0);
        assert_eq!(fu.as_deref(), Some("2"));
        assert_eq!(msgs[0].time_ms, 1_767_323_045_000);
    }

    #[test]
    fn message_flags_and_states() {
        let mut v = view("9", "");
        v.mine = true;
        v.edited = true;
        v.importance = "urgent".into();
        v.mentions_me = true;
        v.send_state = "failed".into();
        v.reactions = vec![ER { emoji: "👍".into(), count: 2, mine: true, ..Default::default() }];
        let m = message_from_view("chat", &v);
        assert!(m.mine && m.edited && m.importance_high && m.mentions_me);
        assert_eq!(m.send_state, SendState::Failed);
        assert_eq!(m.reactions[0].count, 2);
        assert_eq!(m.root_id, None);
        assert_eq!(m.html, "<p>hi</p>");
        v.deleted = true;
        assert_eq!(message_from_view("chat", &v).html, "");
        v.deleted = false;
        v.kind = "call".into();
        v.text.clear();
        v.html.clear();
        v.call_state = "missed".into();
        let c = message_from_view("chat", &v);
        assert!(c.system);
        assert_eq!(c.text, "Verpasster Anruf");
        assert_eq!(c.html, "<p>Verpasster Anruf</p>");
    }

    #[test]
    fn pane_targets() {
        let mut team_of = HashMap::new();
        team_of.insert("19:old@thread.skype".to_string(), "g1".to_string());
        assert_eq!(target_pane("", "", &team_of), None);
        assert_eq!(target_pane("19:g@thread.v2", "", &team_of), Some(PaneItem::Chat("19:g@thread.v2".into())));
        assert_eq!(
            target_pane("19:c@thread.tacv2;messageid=5", "5", &team_of),
            Some(PaneItem::Channel { team: String::new(), channel: "19:c@thread.tacv2".into(), thread: Some("5".into()) })
        );
        assert_eq!(
            target_pane("19:old@thread.skype", "", &team_of),
            Some(PaneItem::Channel { team: "g1".into(), channel: "19:old@thread.skype".into(), thread: None })
        );
    }

    #[test]
    fn activity_from_the_feed() {
        let json = r#"{"messages":[{"id":"1700000000001","composetime":"2026-01-02T03:04:05Z","properties":{"isread":"false","activity":"{\"activityType\":\"mention\",\"activityTimestamp\":\"2026-01-02T03:04:05Z\",\"sourceUserImDisplayName\":\"Ada\",\"sourceUserId\":\"8:orgid:a\",\"sourceThreadId\":\"19:c@thread.tacv2\",\"sourceThreadType\":\"space\",\"sourceThreadTopic\":\"Team\",\"sourceMessageId\":\"7\",\"sourceReplyChainId\":\"5\",\"messagePreview\":\"hallo\"}"}}]}"#;
        let items = teams_cli::api::activity::parse_feed(json);
        assert!(!items.is_empty(), "feed parsed");
        let m = activity_from_engine(&items[0], &HashMap::new());
        assert_eq!(m.kind, ActivityKind::Mention);
        assert!(m.unread);
        assert_eq!(m.actor, "Ada");
        assert_eq!(m.time_ms, 1_767_323_045_000);
        assert!(matches!(m.target, Some(PaneItem::Channel { .. }) | Some(PaneItem::Chat(_)) | None));
    }

    /// The engine's own fixture (src/api/activity.rs `words_items_like_teams`):
    /// a like on one of my chat messages.
    #[test]
    fn reaction_in_chat_shows_in_german_with_emoji() {
        let json = r#"{"messages":[
          {"id":"1","composetime":"2026-11-05T04:42:03Z","properties":{"isread":"true","activity":"{\"activityType\":\"call\",\"activitySubtype\":\"missedCall\",\"activityTimestamp\":\"2026-11-05T04:42:03Z\",\"sourceUserId\":\"8:orgid:a\",\"sourceUserImDisplayName\":\"Randy Northrup\"}"}},
          {"id":"2","composetime":"2026-11-05T06:09:29Z","properties":{"isread":false,"activity":{"activityType":"reactionInChat","activitySubtype":"like","activityTimestamp":"2026-11-05T06:09:29Z","messagePreview":"OST test 5","sourceThreadType":"chat","sourceThreadId":"19:x@unq.gbl.spaces","sourceMessageId":"17","sourceUserId":"8:orgid:a","sourceUserImDisplayName":"Randy Northrup"}}},
          {"id":"3","composetime":"2026-11-26T02:02:45Z","properties":{"isread":false,"activity":{"activityType":"reaction","activitySubtype":"like","activityTimestamp":"2026-11-26T02:02:45Z","sourceUserImDisplayName":"OST Test 2","sourceThreadType":"topic","sourceThreadId":"19:T@thread.tacv2","sourceMessageId":"1795757986832","sourceReplyChainId":"1795757942761","activityContext":"{\"chatModalityType\":\"Conversational\"}"}}}
        ]}"#;
        let items = teams_cli::api::activity::parse_feed(json);
        assert_eq!(items.len(), 3, "reactions are not dropped");
        let team_of = HashMap::new();
        let all: Vec<ActivityItem> = items.iter().map(|a| activity_from_engine(a, &team_of)).collect();
        // newest first: the channel reaction, the chat reaction, the call
        let chan = &all[0];
        assert_eq!(chan.kind, ActivityKind::Reaction);
        assert_eq!(chan.title, "OST Test 2 hat reagiert");
        assert!(chan.unread);
        assert_eq!(
            chan.target,
            Some(PaneItem::Channel { team: String::new(), channel: "19:T@thread.tacv2".into(), thread: Some("1795757942761".into()) })
        );
        let chat = &all[1];
        assert_eq!(chat.kind, ActivityKind::Reaction);
        assert_eq!(chat.title, "Randy Northrup hat reagiert");
        assert_eq!(chat.preview, "👍 auf: OST test 5");
        assert_eq!(chat.context, "Chat mit dir");
        assert_eq!(chat.target, Some(PaneItem::Chat("19:x@unq.gbl.spaces".into())));
        assert_eq!(all[2].kind, ActivityKind::MissedCall);
        assert_eq!(all[2].title, "Verpasster Anruf von Randy Northrup");
    }

    #[test]
    fn calendar_live_needs_online_and_now() {
        let e = Ev {
            id: "e".into(),
            subject: "Daily".into(),
            start_utc: "2026-01-02T10:00:00Z".into(),
            end_utc: "2026-01-02T10:30:00Z".into(),
            join_url: Some("https://teams.microsoft.com/l/meetup-join/x".into()),
            is_online_meeting: true,
            response: "tentativelyAccepted".into(),
            show_as: "tentative".into(),
            location: String::new(),
            ..Default::default()
        };
        let start = time_ms(&e.start_utc);
        let m = calendar_event(&e, start + 60_000);
        assert!(m.live && m.location.is_none());
        assert_eq!(m.rsvp, Rsvp::Tentative);
        assert_eq!(m.show_as, ShowAs::Tentative);
        assert!(!calendar_event(&e, start - 1).live);
        assert!(!calendar_event(&e, m.end_ms).live);
        let off = Ev { join_url: None, is_online_meeting: false, ..e.clone() };
        assert!(!calendar_event(&off, start + 60_000).live);
        let mine = Ev { is_organizer: true, ..e };
        assert_eq!(calendar_event(&mine, 0).rsvp, Rsvp::Organizer);
    }

    #[test]
    fn previews_are_one_short_line() {
        assert_eq!(preview_text("a\n  b\tc"), "a b c");
        assert!(preview_text(&"x".repeat(500)).chars().count() <= 161);
    }
}
