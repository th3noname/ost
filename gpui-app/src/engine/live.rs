//! The live backend: maps `Cmd`s onto `teams_cli` calls and pushes onto `Event`s.
//!
//! Follows the engine's own front end (`src/tui/backend.rs`): a fresh
//! `TeamsClient::new()` per command so renewed tokens are used, one tokio
//! task per command so a slow request never blocks another, and Trouter
//! push through `event_hub`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};
use teams_cli::api::client::TeamsClient;
use teams_cli::api::{self, calendar, messages};
use teams_cli::event_hub::{self, EventKind};
use tokio::task::AbortHandle;

use super::call::CallSession;
use super::map;
use super::{Cmd, Event};
use crate::model::*;

type Ev = UnboundedSender<Event>;

/// Messages per page of a conversation.
const PAGE: usize = 50;
/// Chats asked for.
const CHAT_LIMIT: usize = 100;
/// Activity items asked for.
const ACTIVITY_LIMIT: usize = 50;
/// Presence of the watched people is refreshed this often.
const PRESENCE_EVERY: Duration = Duration::from_secs(60);

/// What the push handler needs to know about a conversation.
#[derive(Clone)]
struct Known {
    title: String,
    group: bool,
    muted: bool,
}

#[derive(Default)]
struct Shared {
    /// Per conversation: the token of the next older page (None = start reached).
    older: Mutex<HashMap<ConvId, Option<String>>>,
    /// Channel id -> team id (for panes), from the last team list.
    team_of: Mutex<HashMap<String, String>>,
    /// Chat and channel titles (for notifications).
    known: Mutex<HashMap<String, Known>>,
    /// Calendar event id -> what an RSVP needs.
    rsvp: Mutex<HashMap<String, calendar::RsvpTarget>>,
    /// The range of the last calendar load, to refresh after an RSVP.
    cal_range: Mutex<Option<(i64, i64)>>,
    /// Id of the newest activity item (for "mark all read").
    newest_activity: Mutex<Option<String>>,
    /// Peers whose presence is polled.
    watch: Mutex<HashSet<Mri>>,
    me: Mutex<Me>,
    /// Message ids already notified (the offline queue is replayed on reconnect).
    notified: Mutex<VecDeque<String>>,
    started: AtomicBool,
    /// A debounced reload of the chat list / the activity feed is queued.
    chats_pending: AtomicBool,
    activity_pending: AtomicBool,
    tasks: Mutex<Vec<AbortHandle>>,
    /// Calls and meetings (engine/call.rs).
    call: Arc<CallSession>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn emit(ev: &Ev, e: Event) {
    let _ = ev.unbounded_send(e);
}

fn fail(ev: &Ev, what: &str, e: &anyhow::Error) {
    tracing::warn!("{what}: {e:#}");
    emit(ev, Event::Error(map::error_text(what, e)));
}

pub async fn run(mut cmds: UnboundedReceiver<Cmd>, ev: Ev) {
    let st = Arc::new(Shared::default());
    while let Some(cmd) = cmds.next().await {
        let (st, ev) = (st.clone(), ev.clone());
        tokio::spawn(async move { handle(cmd, st, ev).await });
    }
}

async fn handle(cmd: Cmd, st: Arc<Shared>, ev: Ev) {
    match cmd {
        Cmd::Start => start(st, ev).await,
        Cmd::SignIn => sign_in(st, ev).await,
        Cmd::SignOut => sign_out(st, ev),
        Cmd::LoadChats => {
            if let Err(e) = load_chats(&st, &ev).await {
                fail(&ev, "Chats konnten nicht geladen werden", &e);
            }
        }
        Cmd::LoadTeams => {
            if let Err(e) = load_teams(&st, &ev).await {
                fail(&ev, "Teams konnten nicht geladen werden", &e);
            }
        }
        Cmd::LoadMessages { conv, older } => {
            if let Err(e) = load_messages(&st, &ev, conv, older).await {
                fail(&ev, "Nachrichten konnten nicht geladen werden", &e);
            }
        }
        Cmd::Send { conv, html, local_id } => {
            let result = send(&conv, &conv, None, &html).await.map_err(|e| map::error_text("Senden fehlgeschlagen", &e));
            emit(&ev, Event::SendResult { conv, local_id, result });
        }
        Cmd::Reply { channel, root_id, html, local_id } => {
            let thread = format!("{channel};messageid={root_id}");
            let result = send(&channel, &thread, Some(&root_id), &html)
                .await
                .map_err(|e| map::error_text("Antwort fehlgeschlagen", &e));
            emit(&ev, Event::SendResult { conv: channel, local_id, result });
        }
        Cmd::MarkRead { conv } => {
            let r = async {
                let c = TeamsClient::new().await?;
                messages::mark_chat_read_to_latest(&c, &conv).await
            }
            .await;
            if let Err(e) = r {
                // Not worth an error banner: the chat just stays unread.
                tracing::warn!("mark read failed: {e:#}");
            }
        }
        Cmd::React { conv, message_id, emoji, on } => {
            if let Err(e) = react(&ev, conv, message_id, emoji, on).await {
                fail(&ev, "Reaktion fehlgeschlagen", &e);
            }
        }
        Cmd::LoadActivity => {
            if let Err(e) = load_activity(&st, &ev).await {
                fail(&ev, "Aktivität konnte nicht geladen werden", &e);
            }
        }
        Cmd::MarkActivityRead { id } => {
            if let Err(e) = mark_activity_read(&st, &ev, id).await {
                fail(&ev, "Aktivität konnte nicht als gelesen markiert werden", &e);
            }
        }
        Cmd::LoadCalendar { start_ms, end_ms } => {
            if let Err(e) = load_calendar(&st, &ev, start_ms, end_ms).await {
                fail(&ev, "Kalender konnte nicht geladen werden", &e);
            }
        }
        Cmd::Rsvp { event_id, rsvp } => {
            if let Err(e) = answer_invitation(&st, &ev, event_id, rsvp).await {
                fail(&ev, "Zusage konnte nicht gesendet werden", &e);
            }
        }
        Cmd::LoadPresence { mris } => {
            lock(&st.watch).extend(mris.iter().cloned());
            if let Err(e) = refresh_presence(&st, &ev, mris).await {
                fail(&ev, "Status konnte nicht geladen werden", &e);
            }
        }
        Cmd::SetAvailability(a) => {
            if let Err(e) = set_availability(&st, &ev, a).await {
                fail(&ev, "Status konnte nicht gesetzt werden", &e);
            }
        }
        cmd @ (Cmd::Call { .. }
        | Cmd::TestCall
        | Cmd::Answer { .. }
        | Cmd::Decline
        | Cmd::JoinMeeting { .. }
        | Cmd::LeaveMeeting
        | Cmd::SetMuted(_)
        | Cmd::SetCamera(_)
        | Cmd::SetSharing(_)
        | Cmd::RaiseHand(_)) => {
            st.call.handle(cmd, &ev).await;
        }
    }
}

// ------------------------------------------------------------------ session

async fn start(st: Arc<Shared>, ev: Ev) {
    if !teams_cli::auth::has_credentials() {
        emit(&ev, Event::Session(Session::SignedOut));
        return;
    }
    emit(&ev, Event::Session(Session::SignedIn));
    start_session(st, ev).await;
}

/// The steps after a sign-in: who am I, push, presence polling. Once.
async fn start_session(st: Arc<Shared>, ev: Ev) {
    if st.started.swap(true, Ordering::SeqCst) {
        return;
    }
    emit(&ev, Event::Conn(ConnState::Connecting));
    let client = match TeamsClient::new().await {
        Ok(c) => c,
        Err(e) => {
            st.started.store(false, Ordering::SeqCst);
            emit(&ev, Event::Conn(ConnState::Offline));
            fail(&ev, "Anmeldung nicht möglich", &e);
            return;
        }
    };
    let mri = client.self_mri().unwrap_or_default();
    let mut name = client.display_name().unwrap_or_default();
    if name.is_empty()
        && let Ok(u) = api::whoami_data(&client).await
    {
        name = u.display_name;
    }
    let me = Me { mri: mri.clone(), name, presence: Presence::default() };
    *lock(&st.me) = me.clone();
    emit(&ev, Event::Me(me));

    let known = st.clone();
    let titles: Arc<dyn Fn(&str) -> Option<String> + Send + Sync> =
        Arc::new(move |conv| lock(&known.known).get(conv).map(|k| k.title.clone()));
    let call_listener = st.call.start(ev.clone(), mri.clone(), lock(&st.me).name.clone(), titles);
    lock(&st.tasks).push(call_listener);
    let handles = [spawn_push(st.clone(), ev.clone(), mri.clone()), spawn_presence_poll(st.clone(), ev.clone())];
    lock(&st.tasks).extend(handles);

    // Own presence (best effort; the poller keeps it fresh afterwards).
    if let Err(e) = refresh_presence(&st, &ev, Vec::new()).await {
        tracing::warn!("own presence: {e:#}");
    }
}

async fn sign_in(st: Arc<Shared>, ev: Ev) {
    let pending = match teams_cli::auth::begin_sign_in().await {
        Ok(p) => p,
        Err(e) => {
            emit(&ev, Event::Session(Session::Error(map::error_text("Anmeldung konnte nicht gestartet werden", &e))));
            return;
        }
    };
    emit(
        &ev,
        Event::Session(Session::DeviceCode {
            code: pending.user_code().to_string(),
            url: pending.verification_uri().to_string(),
        }),
    );
    match teams_cli::auth::finish_sign_in(pending).await {
        Ok(missing) => {
            if !missing.is_empty() {
                tracing::warn!("sign-in: secondary tokens missing: {missing:?}");
            }
            emit(&ev, Event::Session(Session::SignedIn));
            start_session(st, ev).await;
        }
        Err(e) => emit(&ev, Event::Session(Session::Error(map::error_text("Anmeldung fehlgeschlagen", &e)))),
    }
}

fn sign_out(st: Arc<Shared>, ev: Ev) {
    for t in lock(&st.tasks).drain(..) {
        t.abort();
    }
    st.started.store(false, Ordering::SeqCst);
    if let Err(e) = teams_cli::auth::sign_out() {
        fail(&ev, "Abmelden fehlgeschlagen", &e);
    }
    lock(&st.older).clear();
    lock(&st.team_of).clear();
    lock(&st.known).clear();
    lock(&st.rsvp).clear();
    lock(&st.watch).clear();
    *lock(&st.newest_activity) = None;
    *lock(&st.me) = Me::default();
    emit(&ev, Event::Conn(ConnState::Offline));
    emit(&ev, Event::Chats(Vec::new()));
    emit(&ev, Event::Teams(Vec::new()));
    emit(&ev, Event::Activity(Vec::new()));
    emit(&ev, Event::Calendar(Vec::new()));
    emit(&ev, Event::Me(Me::default()));
    emit(&ev, Event::Session(Session::SignedOut));
}

// --------------------------------------------------------------------- push

fn spawn_push(st: Arc<Shared>, ev: Ev, me: Mri) -> AbortHandle {
    // Subscribe before the listener starts so no event is missed.
    let mut events = event_hub::subscribe();
    let listener_ev = ev.clone();
    let listener = tokio::spawn(async move {
        let opts = teams_cli::trouter::ListenOptions {
            better_together: false,
            ..teams_cli::trouter::ListenOptions::EMBEDDED
        };
        let mut delay = 5u64;
        loop {
            let r = teams_cli::trouter::listen(opts, std::future::pending).await;
            match r {
                Ok(()) => tracing::warn!("push channel ended"),
                Err(e) => tracing::warn!("push channel stopped: {e:#}"),
            }
            emit(&listener_ev, Event::Conn(ConnState::Offline));
            tokio::time::sleep(Duration::from_secs(delay)).await;
            delay = (delay * 2).min(60);
            emit(&listener_ev, Event::Conn(ConnState::Connecting));
        }
    });
    let reader = tokio::spawn(async move {
        use tokio::sync::broadcast::error::RecvError;
        loop {
            let e = match events.recv().await {
                Ok(e) => e,
                Err(RecvError::Lagged(n)) => {
                    tracing::warn!("missed {n} push events; reloading");
                    let shown: Vec<ConvId> = lock(&st.older).keys().cloned().collect();
                    emit(&ev, Event::Changed(shown));
                    continue;
                }
                Err(RecvError::Closed) => return,
            };
            match e.kind {
                EventKind::Connected => emit(&ev, Event::Conn(ConnState::Connected)),
                EventKind::Call | EventKind::BetterTogether | EventKind::RoomRemote => {}
                EventKind::Chat => on_chat_push(&st, &ev, &me, &e.json),
            }
        }
    });
    // Aborting the reader aborts the listener too (it is dropped with it).
    let listener_abort = listener.abort_handle();
    let reader_abort = reader.abort_handle();
    tokio::spawn(async move {
        let _ = reader.await;
        listener_abort.abort();
    });
    reader_abort
}

/// Reloads a list a moment after a push (bursts count once). Without this
/// the chat list and the activity feed would only ever show what the
/// sign-in loaded.
fn refresh_soon(st: &Arc<Shared>, ev: &Ev, activity: bool) {
    // (no runtime: nothing to schedule on, e.g. in unit tests)
    if tokio::runtime::Handle::try_current().is_err() {
        return;
    }
    let flag = if activity { &st.activity_pending } else { &st.chats_pending };
    if flag.swap(true, Ordering::SeqCst) {
        return;
    }
    let (st, ev) = (st.clone(), ev.clone());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        if activity {
            st.activity_pending.store(false, Ordering::SeqCst);
            if let Err(e) = load_activity(&st, &ev).await {
                tracing::warn!("activity refresh: {e:#}");
            }
        } else {
            st.chats_pending.store(false, Ordering::SeqCst);
            if let Err(e) = load_chats(&st, &ev).await {
                tracing::warn!("chat list refresh: {e:#}");
            }
        }
    });
}

fn on_chat_push(st: &Arc<Shared>, ev: &Ev, me: &str, json: &str) {
    let changed = event_hub::conversation_ids(json);
    if changed.is_empty() {
        return;
    }
    // The activity feed is a conversation of its own (reactions, mentions,
    // calls land there); the others are chats and channels.
    if changed.iter().any(|c| api::activity::is_feed_conversation(c)) {
        refresh_soon(st, ev, true);
    }
    if changed.iter().any(|c| !api::activity::is_feed_conversation(c)) {
        refresh_soon(st, ev, false);
    }
    emit(ev, Event::Changed(changed));
    for m in event_hub::message_events(json) {
        if (!me.is_empty() && m.sender_mri.eq_ignore_ascii_case(me)) || m.text.trim().is_empty() {
            continue;
        }
        {
            let mut seen = lock(&st.notified);
            if !m.message_id.is_empty() {
                if seen.contains(&m.message_id) {
                    continue;
                }
                seen.push_back(m.message_id.clone());
                if seen.len() > 256 {
                    seen.pop_front();
                }
            }
        }
        let known = lock(&st.known).get(&m.conversation_id).cloned();
        let mentioned = !me.is_empty() && m.mentions.iter().any(|x| x.eq_ignore_ascii_case(me));
        if known.as_ref().is_some_and(|k| k.muted) && !m.urgent && !mentioned {
            continue;
        }
        let title = match &known {
            Some(k) if k.group => format!("{} · {}", m.sender_name, k.title),
            _ => m.sender_name.clone(),
        };
        let target = map::target_pane(&m.conversation_id, m.root_id.as_deref().unwrap_or(""), &lock(&st.team_of));
        emit(ev, Event::Notify { title, body: map::preview_text(&m.text), target });
    }
}

// ----------------------------------------------------------------- presence

fn spawn_presence_poll(st: Arc<Shared>, ev: Ev) -> AbortHandle {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(PRESENCE_EVERY).await;
            let mris: Vec<Mri> = lock(&st.watch).iter().cloned().collect();
            if let Err(e) = refresh_presence(&st, &ev, mris).await {
                tracing::warn!("presence poll: {e:#}");
            }
        }
    })
    .abort_handle()
}

/// Fetches the presence of `mris` and of ourselves; answers `Presence` for
/// the people and `Me` for us.
async fn refresh_presence(st: &Shared, ev: &Ev, mris: Vec<Mri>) -> Result<()> {
    let me = lock(&st.me).clone();
    let mut ask = mris.clone();
    if !me.mri.is_empty() && !ask.iter().any(|m| m.eq_ignore_ascii_case(&me.mri)) {
        ask.push(me.mri.clone());
    }
    if ask.is_empty() {
        return Ok(());
    }
    let client = TeamsClient::new().await?;
    let got = api::presence::get_presences(client.http(), &ask).await?;
    let mut people = Vec::new();
    for p in &got {
        let presence = map::presence_of(p);
        if !me.mri.is_empty() && p.mri.eq_ignore_ascii_case(&me.mri) {
            let mut m = lock(&st.me).clone();
            m.presence = presence.clone();
            *lock(&st.me) = m.clone();
            emit(ev, Event::Me(m));
        }
        // Answer under the id that was asked for (case may differ).
        if let Some(asked) = mris.iter().find(|m| m.eq_ignore_ascii_case(&p.mri)) {
            people.push((asked.clone(), presence));
        }
    }
    if !people.is_empty() {
        emit(ev, Event::Presence(people));
    }
    Ok(())
}

async fn set_availability(st: &Shared, ev: &Ev, a: Availability) -> Result<()> {
    let client = TeamsClient::new().await?;
    api::presence::force_availability(client.http(), Some(map::availability_wire(a))).await?;
    // Show it at once; the poll confirms what the service says.
    let mut me = lock(&st.me).clone();
    me.presence.availability = a;
    *lock(&st.me) = me.clone();
    emit(ev, Event::Me(me));
    if let Err(e) = refresh_presence(st, ev, Vec::new()).await {
        tracing::warn!("presence after set: {e:#}");
    }
    Ok(())
}

// -------------------------------------------------------------------- lists

async fn load_chats(st: &Shared, ev: &Ev) -> Result<()> {
    let client = TeamsClient::new().await?;
    let (chats, folders) = tokio::join!(api::list_chats_data(&client, CHAT_LIMIT), api::folders::folders(&client));
    let chats = chats?;
    let favorites: HashSet<String> = match folders {
        Ok(f) => f
            .folders
            .into_iter()
            .filter(|f| f.kind == "Favorites")
            .flat_map(|f| f.items)
            .collect(),
        Err(e) => {
            tracing::warn!("favourites not read: {e:#}");
            HashSet::new()
        }
    };
    let me = client.self_mri().unwrap_or_default();
    let name = client.display_name().unwrap_or_default();
    let list = map::chats_from_info(chats, &me, &name, &favorites);
    {
        let mut known = lock(&st.known);
        for c in &list {
            known.insert(c.id.clone(), Known { title: c.name.clone(), group: c.is_group, muted: c.muted });
        }
    }
    emit(ev, Event::Chats(list));
    Ok(())
}

async fn load_teams(st: &Shared, ev: &Ev) -> Result<()> {
    let client = TeamsClient::new().await?;
    let teams = match api::teams::list_teams_csa(&client).await {
        Ok(list) => map::teams_from_list(&list),
        Err(e) => {
            tracing::warn!("team list failed ({e:#}); trying the short list");
            api::tui_teams(&client)
                .await?
                .into_iter()
                .map(|t| Team {
                    channels: t
                        .channels
                        .into_iter()
                        .map(|c| Channel { id: c.id, team_id: t.id.clone(), name: c.name, unread: c.unread, ..Default::default() })
                        .collect(),
                    id: t.id,
                    name: t.name,
                    pinned: false,
                })
                .collect()
        }
    };
    {
        let mut team_of = lock(&st.team_of);
        let mut known = lock(&st.known);
        team_of.clear();
        for t in &teams {
            for c in &t.channels {
                team_of.insert(c.id.clone(), t.id.clone());
                known.insert(c.id.clone(), Known { title: format!("{} › {}", t.name, c.name), group: true, muted: c.muted });
            }
        }
    }
    emit(ev, Event::Teams(teams));
    Ok(())
}

async fn load_messages(st: &Shared, ev: &Ev, conv: ConvId, older: bool) -> Result<()> {
    let token = if older {
        match lock(&st.older).get(&conv).cloned() {
            Some(Some(t)) => Some(t),
            // Start of history reached (or never loaded): nothing older.
            _ => {
                emit(ev, Event::Messages { conv, messages: Vec::new(), older: true, has_more: false, first_unread: None });
                return Ok(());
            }
        }
    } else {
        None
    };
    let client = TeamsClient::new().await?;
    let page = messages::read_timeline_page(&client, &conv, PAGE, token.as_deref()).await?;
    let has_more = page.older.is_some();
    lock(&st.older).insert(conv.clone(), page.older.clone());
    let (list, first_unread) = map::messages_from_views(&conv, &page.messages);
    emit(ev, Event::Messages { conv, messages: list, older, has_more, first_unread: if older { None } else { first_unread } });
    Ok(())
}

// ------------------------------------------------------------------ sending

/// Posts `html` to `target` (a chat or channel id, or `<channel>;messageid=<post>`
/// for a reply) and answers the sent message as the timeline shows it.
async fn send(conv: &str, target: &str, root: Option<&str>, html: &str) -> Result<Message> {
    if html.trim().is_empty() {
        return Err(anyhow!("Die Nachricht ist leer"));
    }
    let client = TeamsClient::new().await?;
    let url = format!("{}/v1/users/ME/conversations/{}/messages", client.chat_service_url(), api::path_segment(target));
    let mut body = serde_json::json!({
        "content": html,
        "messagetype": "RichText/Html",
        "contenttype": "text",
    });
    if let Some(name) = client.display_name() {
        body["imdisplayname"] = serde_json::Value::String(name);
    }
    let reply: serde_json::Value = client.chat_post(&url, &body).await?.json().await.unwrap_or_default();
    // The service names the message by its arrival time.
    let id = match reply.get("OriginalArrivalTime") {
        Some(serde_json::Value::Number(n)) => n.to_string(),
        Some(serde_json::Value::String(s)) => s.clone(),
        _ => String::new(),
    };
    if !id.is_empty()
        && let Ok(v) = messages::read_message(&client, target, &id).await
    {
        let mut m = map::message_from_view(conv, &v);
        if m.root_id.is_none() {
            m.root_id = root.map(str::to_string);
        }
        return Ok(m);
    }
    // Sent, but not readable back yet: show what we know.
    let me = client.self_mri().unwrap_or_default();
    let safe = teams_cli::html_safe::sanitize(html);
    Ok(Message {
        id: if id.is_empty() { format!("sent-{}", teams_cli::clock::now_ms()) } else { id },
        conv: conv.to_string(),
        sender: client.display_name().unwrap_or_default(),
        sender_mri: me,
        mine: true,
        time_ms: teams_cli::clock::now_ms(),
        text: teams_cli::html_safe::text(&safe),
        html: safe,
        root_id: root.map(str::to_string),
        ..Default::default()
    })
}

/// The Teams reaction key of an emoji (the six Teams offers).
fn reaction_key(emoji: &str) -> Option<&'static str> {
    let e = emoji.trim_end_matches('\u{fe0f}');
    Some(match e {
        "👍" => "like",
        "❤" => "heart",
        "😆" | "😂" => "laugh",
        "😮" => "surprised",
        "😢" => "sad",
        "😠" => "angry",
        _ => return None,
    })
}

async fn react(ev: &Ev, conv: ConvId, message_id: String, emoji: String, on: bool) -> Result<()> {
    // A Teams key ("like", "1f389_partypopper") or one of the classic emoji.
    let key = match reaction_key(&emoji) {
        Some(k) => k.to_string(),
        None if !emoji.is_empty() && emoji.is_ascii() => emoji.clone(),
        None => anyhow::bail!("Die Reaktion {emoji} ist nicht verfügbar"),
    };
    let client = TeamsClient::new().await?;
    messages::set_reaction(&client, &conv, &message_id, &key, on).await?;
    // Show the new counts.
    if let Ok(v) = messages::read_message(&client, &conv, &message_id).await {
        emit(ev, Event::Message(map::message_from_view(&conv, &v)));
    }
    Ok(())
}

// ----------------------------------------------------------------- activity

async fn load_activity(st: &Shared, ev: &Ev) -> Result<()> {
    let client = TeamsClient::new().await?;
    let feed = api::activity::feed(&client, ACTIVITY_LIMIT).await?;
    *lock(&st.newest_activity) = feed.first().map(|a| a.id.clone());
    let team_of = lock(&st.team_of).clone();
    let items = feed.iter().map(|a| map::activity_from_engine(a, &team_of)).collect();
    emit(ev, Event::Activity(items));
    Ok(())
}

async fn mark_activity_read(st: &Shared, ev: &Ev, id: Option<String>) -> Result<()> {
    let client = TeamsClient::new().await?;
    match id {
        Some(id) => api::activity::mark_item_read(&client, &id).await?,
        None => {
            let cached = lock(&st.newest_activity).clone();
            let newest = match cached {
                Some(n) => n,
                None => api::activity::feed(&client, 1).await?.first().map(|a| a.id.clone()).context("Keine Aktivität")?,
            };
            api::activity::mark_read(&client, &newest).await?;
        }
    }
    load_activity(st, ev).await
}

// ----------------------------------------------------------------- calendar

async fn load_calendar(st: &Shared, ev: &Ev, start_ms: i64, end_ms: i64) -> Result<()> {
    let client = TeamsClient::new().await?;
    let events = calendar::calendar_view(&client, &map::graph_time(start_ms), &map::graph_time(end_ms)).await?;
    *lock(&st.cal_range) = Some((start_ms, end_ms));
    {
        let mut rsvp = lock(&st.rsvp);
        for e in &events {
            rsvp.insert(
                e.id.clone(),
                calendar::RsvpTarget {
                    id: e.id.clone(),
                    ical_uid: e.ical_uid.clone(),
                    event_type: e.event_type.clone(),
                    start_utc: e.start_utc.clone(),
                },
            );
        }
    }
    let now = teams_cli::clock::now_ms();
    let mut list: Vec<CalendarEvent> = events.iter().map(|e| map::calendar_event(e, now)).collect();
    list.sort_by_key(|e| (e.start_ms, e.end_ms));
    emit(ev, Event::Calendar(list));
    Ok(())
}

async fn answer_invitation(st: &Shared, ev: &Ev, event_id: String, rsvp: Rsvp) -> Result<()> {
    let wire = map::rsvp_wire(rsvp).context("Diese Antwort gibt es nicht")?;
    let target = lock(&st.rsvp)
        .get(&event_id)
        .cloned()
        .unwrap_or_else(|| calendar::RsvpTarget { id: event_id.clone(), ..Default::default() });
    let client = TeamsClient::new().await?;
    calendar::respond(&client, &target, wire, true, "").await?;
    let range = *lock(&st.cal_range);
    if let Some((s, e)) = range {
        load_calendar(st, ev, s, e).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reactions_map_to_teams_keys() {
        assert_eq!(reaction_key("👍"), Some("like"));
        assert_eq!(reaction_key("❤️"), Some("heart"));
        assert_eq!(reaction_key("🎉"), None);
    }

    #[tokio::test]
    async fn meeting_commands_without_a_call_do_nothing() {
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        let st = Arc::new(Shared::default());
        // No call: leaving, muting, camera, hand and answering are no-ops.
        for cmd in [
            Cmd::LeaveMeeting,
            Cmd::SetMuted(true),
            Cmd::SetCamera(true),
            Cmd::SetSharing(false),
            Cmd::RaiseHand(true),
            Cmd::Answer { video: false },
            Cmd::Decline,
        ] {
            handle(cmd, st.clone(), tx.clone()).await;
        }
        assert!(rx.try_next().is_err(), "nothing was emitted");
        // A join link that is none: an error, and no meeting window.
        handle(Cmd::JoinMeeting { join_url: "x".into() }, st.clone(), tx.clone()).await;
        match rx.next().await {
            Some(Event::Error(m)) => assert_eq!(m, "Der Meeting-Link ist ungültig"),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn push_notifies_only_for_others_once() {
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        let st = Arc::new(Shared::default());
        lock(&st.known).insert("19:b@thread.v2".into(), Known { title: "Projekt".into(), group: true, muted: false });
        let msg = |from: &str| {
            format!(
                r#"{{"resourceType":"NewMessage","resourceLink":"https://x/v1/users/ME/conversations/19:b@thread.v2/messages/2","resource":{{"id":"2","messagetype":"Text","content":"hallo   welt","imdisplayname":"Ada","from":"https://x/v1/users/ME/contacts/{from}","conversationLink":"https://x/v1/users/ME/conversations/19:b@thread.v2"}}}}"#
            )
        };
        on_chat_push(&st, &tx, "8:orgid:me", &msg("8:orgid:me"));
        let mut got = Vec::new();
        while let Ok(e) = rx.try_recv() {
            got.push(e);
        }
        assert!(got.iter().all(|e| !matches!(e, Event::Notify { .. })));
        assert!(got.iter().any(|e| matches!(e, Event::Changed(_))));

        on_chat_push(&st, &tx, "8:orgid:me", &msg("8:orgid:other"));
        on_chat_push(&st, &tx, "8:orgid:me", &msg("8:orgid:other"));
        let mut notes = Vec::new();
        while let Ok(e) = rx.try_recv() {
            if let Event::Notify { title, body, target } = e {
                notes.push((title, body, target));
            }
        }
        assert_eq!(notes.len(), 1, "a replayed message notifies once");
        assert_eq!(notes[0].1, "hallo welt");
        assert_eq!(notes[0].2, Some(PaneItem::Chat("19:b@thread.v2".into())));
        assert!(notes[0].0.ends_with("Projekt"));
    }
}
