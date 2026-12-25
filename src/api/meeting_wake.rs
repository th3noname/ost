// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! What Teams 26334 writes to a meeting chat when you act in it
//! (TASK-0894): its `alerts` "true" (unmuted) and its
//! `lastMeetingUnhideTime` (now, only when it isn't set yet), which lists a
//! declined meeting's chat again. Four acts, read from Teams' shared worker
//! (notes: ~/.local/share/ost-remaining/teams26334-send-unmute-notes.txt):
//!
//! - sending (sendMessageInConv's autoEnableConversationAlerts, awaited
//!   before the message is posted);
//! - joining the meeting (the call's first Connected state:
//!   autoEnableMeetingConversationAlerts);
//! - an @mention of you in the chat reaching your activity feed
//!   (handleConversationMention);
//! - unmuting it from its menu (setChatConversationMuteStatus).
//!
//! Teams reads the chat from its store, with no request of its own; OST
//! reads it from what its last chat list read said ([`note`]).

use super::chat::{
    MEETINGS_USER_PARTICIPATES_IN, MeetingChatSettings, RsvpMode, RsvpSettings,
    declined_meeting_hidden_in,
};
use super::client::TeamsClient;
use std::collections::HashMap;

/// What you did in a meeting chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Sent a message in it.
    Send,
    /// Joined its meeting.
    Join,
    /// Unmuted it from its menu.
    MenuUnmute,
    /// Were @mentioned in it (an activity of type mentionInChat).
    Mention,
}

/// A meeting chat as the last chat list read had it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatState {
    /// Its `alerts` says something (you or Teams muted or unmuted it;
    /// Teams' `alerts !== undefined`).
    pub alerts_set: bool,
    /// Your RSVP (`meetingInfo`'s rsvpStatus).
    pub rsvp: Option<String>,
    /// Its `lastMeetingUnhideTime` (0: none).
    pub unhide_ms: i64,
    /// Its history-hidden time (0: none), for the declined-meeting rule.
    pub history_hidden_ms: i64,
    /// When its last message came (its RSVP mode's input).
    pub last_message_ms: Option<i64>,
    /// A live chat (`isLiveChatEnabled`: a town hall's comment stream),
    /// which the send path leaves alone (Teams' `_5`).
    pub live_chat: bool,
    /// Hidden for a reason besides the decline (Hide, Remove chat history,
    /// until something newer is said): still hidden once unhidden.
    pub hidden_otherwise: bool,
}

/// What Teams writes for an act: `alerts` "true", `lastMeetingUnhideTime`
/// now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wake {
    pub unmute: bool,
    pub unhide: bool,
}

impl Wake {
    pub fn any(&self) -> bool {
        self.unmute || self.unhide
    }
}

/// Teams' answer to `act` in a meeting chat (`c`) in its RSVP mode, with
/// your meeting-chat notification settings `s` (shared worker modules
/// 306743 and 141703; the send path's w_, the join's kX):
///
/// - Send: nothing in a live chat. A chat whose alerts say nothing is
///   unmuted when its mode and your settings muted it by default: v2 and
///   v2Declined by your RSVP's switch (a declined meeting's chat only in
///   v2Declined); v1 an Accepted meeting's when accepted meetings' value is
///   "Mute until I join or send a message", Declined and Follow never,
///   anything else by tentative meetings' value; legacy by
///   meetingChatNotification's. A declined meeting's chat with no unhide
///   time gets one, in every mode.
/// - Join: the same, except that v1 unmutes Declined and Follow meetings'
///   chats too, and a live chat isn't left out.
/// - Mention: the unhide, for a chat hidden as a declined meeting's.
/// - Menu unmute: the unhide, for a declined meeting's chat with none.
pub fn wake_for(act: Act, c: &ChatState, mode: RsvpMode, s: &MeetingChatSettings) -> Wake {
    // (Teams' tk: no RSVP, or one it doesn't know, is "None".)
    let rsvp = c.rsvp.as_deref().unwrap_or("None");
    let resurface = rsvp == "Declined" && c.unhide_ms <= 0;
    match act {
        Act::MenuUnmute => Wake {
            unmute: false,
            unhide: resurface,
        },
        Act::Mention => Wake {
            unmute: false,
            unhide: declined_meeting_hidden_in(
                mode,
                c.rsvp.as_deref(),
                c.unhide_ms,
                c.history_hidden_ms,
            ),
        },
        Act::Send if c.live_chat => Wake::default(),
        Act::Send | Act::Join => {
            let participates = |v: &str| v == MEETINGS_USER_PARTICIPATES_IN;
            let unmute = !c.alerts_set
                && match mode {
                    // (Xs: a declined meeting's chat only in v2Declined;
                    // each by its RSVP's switch.)
                    RsvpMode::V2 | RsvpMode::V2Declined => {
                        (rsvp != "Declined" || mode == RsvpMode::V2Declined)
                            && s.muted(mode, Some(rsvp))
                    }
                    RsvpMode::Legacy => participates(s.meeting_chat_notification),
                    RsvpMode::V1 => match rsvp {
                        "Accepted" => participates(s.for_accepted),
                        "Declined" | "Follow" => act == Act::Join,
                        _ => participates(s.for_tentative),
                    },
                };
            Wake {
                unmute,
                unhide: resurface,
            }
        }
    }
}

/// Whether Teams answers `act` at all (its flags, from ECS, else its own
/// defaults: on, but the mention's off for a personal account).
pub fn enabled(act: Act) -> bool {
    enabled_from(
        act,
        &|ns, key| super::ecs::setting(ns, key),
        super::ecs::personal(),
    )
}

/// [`enabled`] with ECS's settings from `get`.
fn enabled_from(
    act: Act,
    get: &dyn Fn(&str, &str) -> Option<serde_json::Value>,
    personal: bool,
) -> bool {
    let flag = |ns: &str, key: &str, default: bool| {
        get(ns, key).and_then(|v| v.as_bool()).unwrap_or(default)
    };
    match act {
        // (Messaging.enableMeetingChatAutoUnmute; the calling code's own
        // for the join.)
        Act::Send => flag("messaging", "enableMeetingChatAutoUnmute", true),
        Act::Join => flag("calling", "enableMeetingChatAutoUnmute", true),
        // (config-prod on, config-life off.)
        Act::Mention => flag(
            "meetingConversation",
            "enableMCRSVPMentionUnhidesDeclinedChat",
            !personal,
        ),
        Act::MenuUnmute => true,
    }
}

/// The meeting chats the last list reads named, for this sign-in.
#[derive(Default)]
struct Store {
    session: u64,
    chats: HashMap<String, ChatState>,
    /// Meeting chats an @mention of you in your activity feed named that
    /// haven't been answered yet (their chat not listed yet).
    mentions: std::collections::HashSet<String>,
    /// The feed items already taken: each mention is answered once a
    /// sign-in, as Teams' feed subscription delivers each item once (an
    /// old mention mustn't undo a decline that came after it: Codex on
    /// #835).
    seen_mentions: std::collections::HashSet<String>,
    /// What was written this sign-in: when the writes were done, the act's
    /// own time, and the writes ([`woken_since`]).
    woken: Vec<(i64, i64, Woken)>,
    /// Your own last Mute/Unmute and Hide/Show of each chat, by when you
    /// did it ([`own_act`]).
    own: HashMap<(String, Field), i64>,
}

/// A chat's setting that both a wake and your own act write: its alerts
/// (Mute, Unmute) or whether it's listed (Hide, Show).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Alerts,
    Hidden,
}

/// Note that you set chat `id`'s `field` yourself at `at_ms` (when you did
/// it, before its write goes): a wake of an act before then no longer
/// speaks for that field, so a list read replaying what was written since
/// it started doesn't undo you (Codex on #835). A wake of a later act does
/// (a send after you muted unmutes, as in Teams).
pub fn own_act(session: u64, id: &str, field: Field, at_ms: i64) {
    with_store(|s| {
        if s.session == session {
            let at = s.own.entry((id.to_string(), field)).or_insert(at_ms);
            *at = (*at).max(at_ms);
        }
    });
}

/// Your own act noted at `at_ms` didn't get written: the earlier wakes
/// speak for the field again (unless you acted again since).
pub fn own_act_failed(session: u64, id: &str, field: Field, at_ms: i64) {
    with_store(|s| {
        let key = (id.to_string(), field);
        if s.session == session && s.own.get(&key) == Some(&at_ms) {
            s.own.remove(&key);
        }
    });
}

/// What of `w` (written for an act at `act_ms`) still stands against your
/// own acts since.
fn claims(st: &Store, act_ms: i64, w: &Woken) -> Woken {
    let after = |field| {
        st.own
            .get(&(w.chat_id.clone(), field))
            .is_none_or(|own| *own <= act_ms)
    };
    let mut w = w.clone();
    w.wake.unmute &= after(Field::Alerts);
    w.wake.unhide &= after(Field::Hidden);
    w
}

/// How many writes [`woken_since`] keeps.
const WOKEN_KEPT: usize = 200;

#[cfg(not(test))]
static STORE: std::sync::Mutex<Option<Store>> = std::sync::Mutex::new(None);
#[cfg(test)]
thread_local! {
    static STORE: std::cell::RefCell<Option<Store>> = const { std::cell::RefCell::new(None) };
}

fn with_store<T>(f: impl FnOnce(&mut Store) -> T) -> T {
    #[cfg(not(test))]
    {
        let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
        f(s.get_or_insert_with(Store::default))
    }
    #[cfg(test)]
    {
        STORE.with(|s| f(s.borrow_mut().get_or_insert_with(Store::default)))
    }
}

/// Keep a meeting chat as a chat list read of sign-in `session` has it.
pub fn note(session: u64, id: &str, state: ChatState) {
    with_store(|s| {
        if s.session != session {
            *s = Store {
                session,
                ..Default::default()
            };
        }
        s.chats.insert(id.to_string(), state);
    });
}

/// A meeting chat as kept for sign-in `session`.
pub fn state(session: u64, id: &str) -> Option<ChatState> {
    with_store(|s| {
        (s.session == session)
            .then(|| s.chats.get(id).cloned())
            .flatten()
    })
}

/// Note your activity feed's @mentions of you in meeting chats, as (feed
/// item id, chat id) (Teams' mentionInChat items: every one at start, then
/// each new one). An item already noted this sign-in counts no more.
pub fn mentioned(session: u64, items: impl IntoIterator<Item = (String, String)>) {
    with_store(|s| {
        if s.session != session {
            *s = Store {
                session,
                ..Default::default()
            };
        }
        for (item, chat) in items {
            if chat.starts_with("19:meeting_") && s.seen_mentions.insert(item) {
                s.mentions.insert(chat);
            }
        }
    });
}

/// Teams' answer to the @mentions noted so far ([`mentioned`]): each named
/// chat hidden as a declined meeting's is listed again. Run when the feed
/// is read and when the chat list is: a mention is answered once its chat
/// is listed (a feed read before the list knows no chat yet), then
/// forgotten.
pub async fn wake_mentions(client: &TeamsClient) -> Vec<Woken> {
    if !enabled(Act::Mention) {
        return Vec::new();
    }
    wake_mentions_with(
        client,
        &super::chat::rsvp_settings(),
        &super::chat::meeting_chat_settings(),
    )
    .await
}

/// [`wake_mentions`] with Teams' RSVP flags `flags` and your settings `s`.
async fn wake_mentions_with(
    client: &TeamsClient,
    flags: &RsvpSettings,
    s: &MeetingChatSettings,
) -> Vec<Woken> {
    let session = client.session();
    let ids: Vec<String> = with_store(|st| {
        if st.session != session {
            return Vec::new();
        }
        let mut ids: Vec<String> = st
            .mentions
            .iter()
            .filter(|id| st.chats.contains_key(*id))
            .cloned()
            .collect();
        ids.sort();
        for id in &ids {
            st.mentions.remove(id);
        }
        ids
    });
    let mut woken = Vec::new();
    for id in ids {
        let wake = wake_with(client, &id, Act::Mention, flags, s).await;
        if wake.unhide {
            let still_hidden = state(session, &id).is_some_and(|c| c.hidden_otherwise);
            woken.push(Woken {
                chat_id: id,
                wake,
                still_hidden,
            });
        }
    }
    woken
}

/// Note that you set a chat's `alerts` yourself (Mute or Unmute): it says
/// something now.
pub fn alerts_written(session: u64, id: &str) {
    with_store(|s| {
        if s.session == session
            && let Some(c) = s.chats.get_mut(id)
        {
            c.alerts_set = true;
        }
    });
}

/// What [`wake`] wrote to a chat, for the chat list to show at once: the
/// chat, the wake, and whether it stays hidden for another reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Woken {
    pub chat_id: String,
    pub wake: Wake,
    pub still_hidden: bool,
}

fn woken_sender() -> &'static tokio::sync::broadcast::Sender<Woken> {
    static TX: std::sync::OnceLock<tokio::sync::broadcast::Sender<Woken>> =
        std::sync::OnceLock::new();
    TX.get_or_init(|| tokio::sync::broadcast::channel(64).0)
}

/// Each chat [`wake`] writes to, as it's written.
pub fn woken() -> tokio::sync::broadcast::Receiver<Woken> {
    woken_sender().subscribe()
}

/// Teams' answer to `act` in `chat_id`, written: `alerts` "true", then
/// `lastMeetingUnhideTime` now, as Teams sets them (each a property PUT).
/// Nothing for a chat that isn't a meeting chat or that no list read has
/// named (Teams' store hasn't it either), or when Teams' flag for `act` is
/// off. A failed write is logged and ends there, as in Teams (the send goes
/// on).
pub async fn wake(client: &TeamsClient, chat_id: &str, act: Act) -> Wake {
    if !enabled(act) {
        return Wake::default();
    }
    wake_with(
        client,
        chat_id,
        act,
        &super::chat::rsvp_settings(),
        &super::chat::meeting_chat_settings(),
    )
    .await
}

/// Teams' answer to a send in a meeting chat, kept off the message's way:
/// [`SendWake::before`] takes the time (the unhide time Teams writes, from
/// before the post) and the settings; [`SendWake::start`], once the message
/// request is done, makes the writes in a task of their own. A property
/// write that hangs or is throttled never holds a message (and a 429 on it
/// can't close the chat service's gate in front of the post); Teams writes
/// first, but the result is the same: the time is the one before the send,
/// and the chat's hidden state comes from the same store either way.
pub struct SendWake {
    chat_id: String,
    at: i64,
    flags: RsvpSettings,
    settings: MeetingChatSettings,
}

impl SendWake {
    /// None when Teams wouldn't answer a send in `chat_id` at all.
    pub fn before(chat_id: &str) -> Option<Self> {
        if !chat_id.starts_with("19:meeting_") || !enabled(Act::Send) {
            return None;
        }
        Some(Self {
            chat_id: chat_id.to_string(),
            at: crate::clock::now_ms(),
            flags: super::chat::rsvp_settings(),
            settings: super::chat::meeting_chat_settings(),
        })
    }

    /// The writes, in their own task with their own handle on the client;
    /// the task's handle, for tests.
    pub fn start(self, client: &TeamsClient) -> tokio::task::JoinHandle<Wake> {
        let client = client.detached();
        tokio::spawn(async move {
            wake_with_at(
                &client,
                &self.chat_id,
                Act::Send,
                &self.flags,
                &self.settings,
                self.at,
            )
            .await
        })
    }
}

/// A [`SendWake`] that starts when this is dropped: at every way out of a
/// send that returns from several places (the outbox's retries).
pub struct StartOnDrop(Option<(SendWake, TeamsClient)>);

impl SendWake {
    /// Started when the returned guard goes, with a handle on `client` as
    /// it is now.
    pub fn start_when_dropped(self, client: &TeamsClient) -> StartOnDrop {
        StartOnDrop(Some((self, client.detached())))
    }
}

impl StartOnDrop {
    /// The writes go with `client` from now, the act's time as it was: the
    /// outbox's after a 401 renewed it (the handle taken at the start holds
    /// the token the service refused; Codex on #835).
    pub fn renewed(&mut self, client: &TeamsClient) {
        if let Some((_, c)) = self.0.as_mut() {
            *c = client.detached();
        }
    }

    /// No writes at all: the send isn't this sign-in's after all (a renewal
    /// that took another account's tokens, which the writer check refuses).
    pub fn cancel(&mut self) {
        self.0 = None;
    }
}

impl Drop for StartOnDrop {
    fn drop(&mut self) {
        if let Some((w, client)) = self.0.take()
            && tokio::runtime::Handle::try_current().is_ok()
        {
            w.start(&client);
        }
    }
}

/// [`wake`] with Teams' RSVP flags `flags` and your settings `s`.
async fn wake_with(
    client: &TeamsClient,
    chat_id: &str,
    act: Act,
    flags: &RsvpSettings,
    s: &MeetingChatSettings,
) -> Wake {
    wake_with_at(client, chat_id, act, flags, s, crate::clock::now_ms()).await
}

/// [`wake_with`] with the unhide time `now` (the moment of the act).
async fn wake_with_at(
    client: &TeamsClient,
    chat_id: &str,
    act: Act,
    flags: &RsvpSettings,
    s: &MeetingChatSettings,
    now: i64,
) -> Wake {
    if !chat_id.starts_with("19:meeting_") {
        return Wake::default();
    }
    let session = client.session();
    let Some(c) = state(session, chat_id) else {
        return Wake::default();
    };
    let mode = super::chat::rsvp_mode(flags, c.last_message_ms);
    let w = wake_for(act, &c, mode, s);
    if !w.any() {
        return w;
    }
    tracing::info!(
        "meeting chat {act:?}: unmute={} unhide={} (mode {})",
        w.unmute,
        w.unhide,
        mode.name()
    );
    // (Asked again before each write, the first taking time: a field you
    // set yourself since the act isn't written at all, or the service would
    // have the wake after you; Codex on #835.)
    let yours_since = |field| {
        with_store(|st| {
            st.session == session
                && st
                    .own
                    .get(&(chat_id.to_string(), field))
                    .is_some_and(|own| *own > now)
        })
    };
    let mut done = Wake::default();
    if w.unmute && !yours_since(Field::Alerts) {
        match super::channels::set_property(client, chat_id, "alerts", "true").await {
            Ok(()) => done.unmute = true,
            Err(e) => {
                tracing::warn!("meeting chat {act:?}: unmuting failed: {e:#}");
                return done;
            }
        }
    }
    if w.unhide && !yours_since(Field::Hidden) {
        match super::channels::set_property(
            client,
            chat_id,
            "lastMeetingUnhideTime",
            &now.to_string(),
        )
        .await
        {
            Ok(()) => done.unhide = true,
            Err(e) => tracing::warn!("meeting chat {act:?}: unhiding failed: {e:#}"),
        }
    }
    // (Kept as written, so the next act reads it as Teams' store would.)
    let still_hidden = with_store(|st| {
        if st.session != session {
            return c.hidden_otherwise;
        }
        let Some(k) = st.chats.get_mut(chat_id) else {
            return c.hidden_otherwise;
        };
        k.alerts_set |= done.unmute;
        if done.unhide {
            k.unhide_ms = now;
        }
        k.hidden_otherwise
    });
    if done.any() {
        let w = Woken {
            chat_id: chat_id.to_string(),
            wake: done,
            still_hidden,
        };
        // (Shown as far as you haven't set the chat yourself since the act.)
        let shown = with_store(|st| {
            if st.session != session {
                return w.clone();
            }
            if st.woken.len() >= WOKEN_KEPT {
                st.woken.remove(0);
            }
            // (When the writes were done: a list read started before
            // then may hold the old state.)
            st.woken.push((crate::clock::now_ms(), now, w.clone()));
            claims(st, now, &w)
        });
        if shown.wake.any() {
            let _ = woken_sender().send(shown);
        }
    }
    done
}

/// What was written this sign-in at or after `since_ms`: for a chat list
/// read that started before, its rows decided from what the service said
/// then (Codex on #835). Less what you set yourself after the act
/// ([`own_act`]): yours is the later word.
pub fn woken_since(session: u64, since_ms: i64) -> Vec<Woken> {
    with_store(|st| {
        if st.session != session {
            return Vec::new();
        }
        st.woken
            .iter()
            .filter(|(done, _, _)| *done >= since_ms)
            .map(|(_, act, w)| claims(st, *act, w))
            .filter(|w| w.wake.any())
            .collect()
    })
}

#[cfg(test)]
#[path = "meeting_wake_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "meeting_wake_send_tests.rs"]
mod send_tests;
