//! The bridge between the UI and the OST engine.
//!
//! The UI sends [`Cmd`]s; a backend answers with [`Event`]s. Two backends
//! exist: [`crate::demo`] (fixtures, no network: `--demo`) and the live
//! one in this file, running on its own tokio runtime. The store
//! (`store.rs`) owns both channel ends and applies events to `model::Data`.

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

mod call;
pub mod effects;
mod live;
mod map;
mod ringback;
pub mod prefs;

pub use call::devices;

use crate::model::*;

/// Requests from the UI.
#[derive(Clone, Debug)]
pub enum Cmd {
    /// Start (or resume) the session: check credentials, load the basics.
    Start,
    /// Begin a device-code sign-in.
    SignIn,
    SignOut,
    LoadChats,
    LoadTeams,
    LoadMessages { conv: ConvId, older: bool },
    /// Send a message; `html` is Teams HTML (from `crate::markdown`).
    Send { conv: ConvId, html: String, local_id: String },
    /// Reply in a channel thread.
    Reply { channel: ConvId, root_id: String, html: String, local_id: String },
    MarkRead { conv: ConvId },
    React { conv: ConvId, message_id: String, emoji: String, on: bool },
    LoadActivity,
    MarkActivityRead { id: Option<String> },
    /// Load calendar events in [start_ms, end_ms).
    LoadCalendar { start_ms: i64, end_ms: i64 },
    Rsvp { event_id: String, rsvp: Rsvp },
    LoadPresence { mris: Vec<Mri> },
    SetAvailability(Availability),
    // Calls and meetings (engine/call.rs).
    /// Start a call in a chat: 1:1 (rings the other person) or a group
    /// chat's call (rings the members).
    Call { conv: ConvId },
    /// Teams' test call: the Echo bot plays a prompt, records you, plays it back.
    TestCall,
    /// Answer the ringing call; `video`: with the camera.
    Answer { video: bool },
    /// Decline the ringing call.
    Decline,
    JoinMeeting { join_url: String },
    LeaveMeeting,
    SetMuted(bool),
    SetCamera(bool),
    SetSharing(bool),
    RaiseHand(bool),
}

/// Answers and pushes from a backend.
#[derive(Clone, Debug)]
pub enum Event {
    Session(Session),
    Me(Me),
    Conn(ConnState),
    Chats(Vec<Chat>),
    Teams(Vec<Team>),
    /// A page of messages, oldest first; `older` = prepend.
    Messages { conv: ConvId, messages: Vec<Message>, older: bool, has_more: bool, first_unread: Option<String> },
    /// A new or changed message (push, or our own send's echo).
    Message(Message),
    /// Our pending send `local_id` became `message` (or failed).
    SendResult { conv: ConvId, local_id: String, result: Result<Message, String> },
    /// Conversations changed by push: reload them if shown.
    Changed(Vec<ConvId>),
    Activity(Vec<ActivityItem>),
    Calendar(Vec<CalendarEvent>),
    Presence(Vec<(Mri, Presence)>),
    /// The call or meeting we are in (or `Meeting::phase == Ringing` while an
    /// incoming call rings), `None` when there is none.
    Meeting(Option<Meeting>),
    /// A new notification-worthy event (desktop notification).
    Notify { title: String, body: String, target: Option<PaneItem> },
    Error(String),
}

pub struct Channels {
    pub cmd: UnboundedSender<Cmd>,
    pub events: UnboundedReceiver<Event>,
}

/// Starts the live backend on its own tokio runtime (kept alive for the
/// process' lifetime).
pub fn start_live() -> Channels {
    let (cmd_tx, cmd_rx) = unbounded::<Cmd>();
    let (ev_tx, ev_rx) = unbounded::<Event>();
    std::thread::Builder::new()
        .name("ost-engine".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("tokio runtime");
            rt.block_on(live::run(cmd_rx, ev_tx));
        })
        .expect("engine thread");
    Channels { cmd: cmd_tx, events: ev_rx }
}

