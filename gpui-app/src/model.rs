//! UI-side domain model: plain owned data the views render.
//!
//! These are deliberately decoupled from the engine's API structs
//! (`teams_cli::api::*`): `engine.rs` maps engine data into these, and
//! `demo.rs` fills them with fixtures. Views never touch the engine.

use std::collections::HashMap;

/// A conversation id (chat thread id or channel id), as Teams names it.
pub type ConvId = String;
/// A user's MRI (`8:orgid:<guid>`).
pub type Mri = String;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Availability {
    Available,
    Busy,
    DoNotDisturb,
    BeRightBack,
    Away,
    #[default]
    Offline,
}

#[derive(Clone, Debug, Default)]
pub struct Presence {
    pub availability: Availability,
    /// "InACall", "Presenting", … (engine's activity string), if any.
    pub activity: Option<String>,
    pub note: Option<String>,
    pub out_of_office: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Me {
    pub mri: Mri,
    pub name: String,
    pub presence: Presence,
}

/// One row of the chat list: a 1:1 chat, group chat or meeting chat.
#[derive(Clone, Debug, Default)]
pub struct Chat {
    pub id: ConvId,
    pub name: String,
    pub is_group: bool,
    /// Group chats: how many people (with you), when known.
    pub member_count: Option<usize>,
    /// The other person in a 1:1 chat (for presence and avatar).
    pub peer: Option<Mri>,
    pub preview: Option<String>,
    pub preview_sender: Option<String>,
    /// The preview is a system/media text ("Sent an image"): italic.
    pub preview_system: bool,
    /// Milliseconds since the epoch of the last activity (ordering).
    pub activity_ms: i64,
    pub unread: bool,
    pub muted: bool,
    pub pinned: bool,
    /// A call is going on in this chat (shows LIVE / Join).
    pub live_call: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ChannelLayout {
    /// Posts with replies (classic).
    #[default]
    Posts,
    /// Threads (conversational).
    Threads,
}

#[derive(Clone, Debug, Default)]
pub struct Channel {
    pub id: ConvId,
    pub team_id: String,
    pub name: String,
    pub unread: bool,
    pub muted: bool,
    pub pinned: bool,
    pub private: bool,
    pub layout: ChannelLayout,
}

#[derive(Clone, Debug, Default)]
pub struct Team {
    pub id: String,
    pub name: String,
    pub pinned: bool,
    pub channels: Vec<Channel>,
}

#[derive(Clone, Debug, Default)]
pub struct Reaction {
    /// Teams' reaction key (`like`, `heart`, ...).
    pub key: String,
    /// The emoji as Unicode text.
    pub emoji: String,
    pub count: u32,
    pub mine: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SendState {
    #[default]
    Sent,
    Sending,
    Failed,
}

#[derive(Clone, Debug, Default)]
pub struct Attachment {
    pub name: String,
    pub url: Option<String>,
}

/// One card of a message (bot / workflow / connector): its content type
/// (`application/vnd.microsoft.card.adaptive`, `…card.hero`, …) and the raw
/// JSON the engine parsed. Rendered by `ui::cards`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardJson {
    pub content_type: String,
    pub content: serde_json::Value,
}

/// One message (or channel post / reply).
#[derive(Clone, Debug, Default)]
pub struct Message {
    pub id: String,
    pub conv: ConvId,
    pub sender: String,
    pub sender_mri: Mri,
    pub mine: bool,
    /// Milliseconds since the epoch.
    pub time_ms: i64,
    /// Sanitised Teams HTML (the engine's subset: p, br, b/strong, i/em,
    /// u, s, code, pre, blockquote, ul/ol/li, a href, h1-h3, table).
    /// Render with `crate::html`.
    pub html: String,
    /// Plain-text fallback.
    pub text: String,
    /// A system event ("X added Y"): render muted and centred.
    pub system: bool,
    pub edited: bool,
    pub deleted: bool,
    pub importance_high: bool,
    pub mentions_me: bool,
    pub reactions: Vec<Reaction>,
    pub attachments: Vec<Attachment>,
    /// Channel posts: the subject line, if any.
    pub subject: Option<String>,
    /// Channel replies: the root post's id (None for a root post or a chat message).
    pub root_id: Option<String>,
    /// Channel root posts: how many replies.
    pub reply_count: u32,
    pub send_state: SendState,
    /// Cards under the body (empty for ordinary messages).
    pub cards: Vec<CardJson>,
}

/// A loaded slice of one conversation.
#[derive(Clone, Debug, Default)]
pub struct Timeline {
    /// Oldest first.
    pub messages: Vec<Message>,
    pub loading: bool,
    /// More older history exists.
    pub has_more: bool,
    /// Id of the first unread message ("Last read" line above it).
    pub first_unread: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ActivityKind {
    #[default]
    Mention,
    Reply,
    Reaction,
    MissedCall,
    AddedToTeam,
    Other,
}

#[derive(Clone, Debug, Default)]
pub struct ActivityItem {
    pub id: String,
    pub kind: ActivityKind,
    pub title: String,
    pub preview: String,
    /// "Team › Channel", "Chat name", …
    pub context: String,
    pub actor: String,
    pub time_ms: i64,
    pub unread: bool,
    /// Where activating it navigates.
    pub target: Option<crate::model::PaneItem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Rsvp {
    #[default]
    None,
    Accepted,
    Tentative,
    Declined,
    Organizer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ShowAs {
    Free,
    Tentative,
    #[default]
    Busy,
    OutOfOffice,
    WorkingElsewhere,
}

#[derive(Clone, Debug, Default)]
pub struct CalendarEvent {
    pub id: String,
    pub subject: String,
    /// Milliseconds since the epoch (UTC).
    pub start_ms: i64,
    pub end_ms: i64,
    pub all_day: bool,
    pub location: Option<String>,
    pub organizer: String,
    pub join_url: Option<String>,
    pub rsvp: Rsvp,
    pub show_as: ShowAs,
    pub cancelled: bool,
    /// The meeting is running now (join prominently).
    pub live: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ConnState {
    #[default]
    Connecting,
    Connected,
    Offline,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Participant {
    pub id: String,
    pub name: String,
    pub muted: bool,
    pub hand_raised: bool,
    pub video_on: bool,
    pub speaking: bool,
    pub in_lobby: bool,
    /// Key in the engine's frame registry (`teams_cli::calling::frames`)
    /// when this person's video is assigned a receive slot.
    pub video_key: Option<String>,
}

/// Where a call or meeting stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CallPhase {
    /// An incoming call rings (`Meeting::incoming` says who): the UI shows the
    /// answer card, not a meeting.
    Ringing,
    /// Placing a call: the other side rings.
    Calling,
    /// Joining; the media is being set up.
    Connecting,
    /// In the meeting's lobby, waiting to be let in.
    Lobby,
    #[default]
    Connected,
}

/// A call that is ringing here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IncomingCall {
    pub id: String,
    pub caller: String,
    pub caller_mri: Mri,
    /// The caller offers video.
    pub video: bool,
    /// A group chat's call (rings everyone in the chat); its chat.
    pub group: Option<ConvId>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meeting {
    pub id: String,
    pub title: String,
    pub conv: Option<ConvId>,
    pub started_ms: i64,
    pub participants: Vec<Participant>,
    /// Who shares their screen, and the frame-registry key of the share.
    pub share: Option<(String, String)>,
    pub muted: bool,
    pub camera_on: bool,
    pub sharing: bool,
    pub hand_raised: bool,
    pub captions_on: bool,
    /// The latest caption line: (speaker, text).
    pub caption: Option<(String, String)>,
    pub phase: CallPhase,
    /// Phase `Ringing`: the call that rings.
    pub incoming: Option<IncomingCall>,
    /// A call (1:1 or group chat call), not a scheduled/channel meeting.
    pub is_call: bool,
    /// The call's camera/share can be started (the engine accepts video).
    pub can_video: bool,
    pub can_share: bool,
}

/// What a pane tab shows.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PaneItem {
    Chat(ConvId),
    /// A channel; `thread` = a root post id to show as a thread.
    Channel {
        team: String,
        channel: ConvId,
        thread: Option<String>,
    },
    Activity,
    Calendar,
    Meeting(String),
    /// Account, devices and video background.
    Settings,
}

/// The sign-in state the app shows before the workspace.
#[derive(Clone, Debug, Default)]
pub enum Session {
    #[default]
    Unknown,
    SignedOut,
    /// Device-code sign-in in progress: show the code and the URL.
    DeviceCode { code: String, url: String },
    SignedIn,
    Error(String),
}

/// Everything the views read. Owned by `store::Store`.
#[derive(Default)]
pub struct Data {
    pub session: Session,
    pub me: Me,
    pub conn: ConnState,
    pub chats: Vec<Chat>,
    pub teams: Vec<Team>,
    pub timelines: HashMap<ConvId, Timeline>,
    pub presence: HashMap<Mri, Presence>,
    pub activity: Vec<ActivityItem>,
    pub calendar: Vec<CalendarEvent>,
    pub meeting: Option<Meeting>,
    /// Last error to show in the status bar.
    pub last_error: Option<String>,
}

impl Data {
    pub fn chat(&self, id: &str) -> Option<&Chat> {
        self.chats.iter().find(|c| c.id == id)
    }
    pub fn channel(&self, id: &str) -> Option<(&Team, &Channel)> {
        self.teams
            .iter()
            .find_map(|t| t.channels.iter().find(|c| c.id == id).map(|c| (t, c)))
    }
    pub fn unread_activity(&self) -> usize {
        self.activity.iter().filter(|a| a.unread).count()
    }
}
