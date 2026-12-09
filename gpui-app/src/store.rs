//! The app's single source of truth: `model::Data` plus the channel to
//! the backend. Views hold an `Entity<Store>`, read `store.read(cx).data`,
//! and `cx.observe(&store, ..)` to re-render on change.

use futures::StreamExt;
use futures::channel::mpsc::UnboundedSender;
use gpui_kit::*;

use crate::engine::{Channels, Cmd, Event};
use crate::model::*;

/// Store events for things that are not plain state (views may subscribe).
#[derive(Clone, Debug)]
pub enum StoreEvent {
    /// Show a desktop/in-app notification.
    Notify { title: String, body: String, target: Option<PaneItem> },
    /// These conversations changed (push); views showing them reload.
    Changed(Vec<ConvId>),
}

pub struct Store {
    pub data: Data,
    cmd: UnboundedSender<Cmd>,
    next_local: u64,
}

impl EventEmitter<StoreEvent> for Store {}

/// A message in `conv` at `ms`: its chat's last activity (and, with a
/// text, its preview) moves forward; never back. `mine` clears the unread
/// state and names us as sender in groups.
fn bump_chat(d: &mut Data, conv: &str, ms: i64, text: Option<&str>, mine: bool) {
    let me = d.me.name.clone();
    let Some(chat) = d.chats.iter_mut().find(|c| c.id == conv) else { return };
    if ms < chat.activity_ms {
        return;
    }
    chat.activity_ms = ms;
    if let Some(t) = text {
        let line = one_line(t);
        if !line.is_empty() {
            chat.preview = Some(line);
            chat.preview_sender = (mine && chat.is_group).then(|| me);
            chat.preview_system = false;
        }
    }
    if mine {
        chat.unread = false;
    }
}

/// A preview: tags dropped, whitespace collapsed, one short line.
fn one_line(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for ch in s.chars() {
        match ch {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => out.push(ch),
            _ => {}
        }
    }
    let t = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > 160 { t.chars().take(160).collect::<String>() + "…" } else { t }
}

impl Store {
    pub fn new(ch: Channels, cx: &mut Context<Self>) -> Self {
        let Channels { cmd, mut events } = ch;
        cx.spawn(async move |this, cx| {
            while let Some(ev) = events.next().await {
                if this.update(cx, |s, cx| s.apply(ev, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        let s = Self { data: Data::default(), cmd, next_local: 0 };
        s.send(Cmd::Start);
        s
    }

    pub fn send(&self, cmd: Cmd) {
        if self.cmd.unbounded_send(cmd).is_err() {
            tracing::error!("backend gone");
        }
    }

    /// Sends a message optimistically: it shows at once as "sending".
    pub fn send_message(&mut self, conv: ConvId, html: String, text: String, reply_to: Option<String>, cx: &mut Context<Self>) {
        self.next_local += 1;
        let local_id = format!("local-{}", self.next_local);
        let now = jiff::Timestamp::now().as_millisecond();
        let msg = Message {
            id: local_id.clone(),
            conv: conv.clone(),
            sender: self.data.me.name.clone(),
            sender_mri: self.data.me.mri.clone(),
            mine: true,
            time_ms: now,
            html: html.clone(),
            text,
            root_id: reply_to.clone(),
            send_state: SendState::Sending,
            ..Default::default()
        };
        self.data.timelines.entry(conv.clone()).or_default().messages.push(msg.clone());
        // The chat jumps to the top of "Zuletzt" at once (the list reload
        // keeps it there: `bump_chat` is monotonic).
        bump_chat(&mut self.data, &conv, now, Some(&msg.text), true);
        match reply_to {
            Some(root_id) => self.send(Cmd::Reply { channel: conv, root_id, html, local_id }),
            None => self.send(Cmd::Send { conv, html, local_id }),
        }
        cx.notify();
    }

    fn apply(&mut self, ev: Event, cx: &mut Context<Self>) {
        let d = &mut self.data;
        match ev {
            Event::Session(s) => {
                let signed_in = matches!(s, Session::SignedIn);
                d.session = s;
                if signed_in {
                    self.send(Cmd::LoadChats);
                    self.send(Cmd::LoadTeams);
                    self.send(Cmd::LoadActivity);
                }
            }
            Event::Me(me) => d.me = me,
            Event::Conn(c) => d.conn = c,
            Event::Chats(mut c) => {
                // A reload can be older than what we know (our own send, a
                // push): never let a chat's activity or preview go back.
                for new in c.iter_mut() {
                    if let Some(old) = d.chats.iter().find(|o| o.id == new.id)
                        && old.activity_ms > new.activity_ms
                    {
                        new.activity_ms = old.activity_ms;
                        new.preview = old.preview.clone();
                        new.preview_sender = old.preview_sender.clone();
                        new.preview_system = old.preview_system;
                    }
                }
                d.chats = c;
            }
            Event::Teams(t) => d.teams = t,
            Event::Messages { conv, messages, older, has_more, first_unread } => {
                let tl = d.timelines.entry(conv).or_default();
                if older {
                    let mut m = messages;
                    m.append(&mut tl.messages);
                    tl.messages = m;
                } else {
                    // Keep our still-pending sends at the end.
                    let pending: Vec<Message> =
                        tl.messages.drain(..).filter(|m| m.send_state != SendState::Sent).collect();
                    tl.messages = messages;
                    tl.messages.extend(pending);
                    tl.first_unread = first_unread;
                }
                tl.has_more = has_more;
                tl.loading = false;
            }
            Event::Message(m) => {
                if !m.system {
                    bump_chat(d, &m.conv, m.time_ms, Some(&m.text), m.mine);
                }
                let tl = d.timelines.entry(m.conv.clone()).or_default();
                match tl.messages.iter_mut().find(|x| x.id == m.id) {
                    Some(x) => *x = m,
                    None => tl.messages.push(m),
                }
            }
            Event::SendResult { conv, local_id, result } => {
                let conv_id = conv.clone();
                // The server's time replaces the local one (never moves back).
                let sent_ms = result.as_ref().ok().map(|m| m.time_ms);
                let tl = d.timelines.entry(conv).or_default();
                if let Some(x) = tl.messages.iter_mut().find(|x| x.id == local_id) {
                    match result {
                        Ok(m) => *x = m,
                        Err(e) => {
                            x.send_state = SendState::Failed;
                            d.last_error = Some(e);
                        }
                    }
                }
                if let Some(ms) = sent_ms {
                    bump_chat(d, &conv_id, ms, None, true);
                }
            }
            Event::Changed(convs) => cx.emit(StoreEvent::Changed(convs)),
            Event::Activity(a) => d.activity = a,
            Event::Calendar(e) => d.calendar = e,
            Event::Presence(p) => d.presence.extend(p),
            Event::Meeting(m) => d.meeting = m,
            Event::Notify { title, body, target } => cx.emit(StoreEvent::Notify { title, body, target }),
            Event::Error(e) => d.last_error = Some(e),
        }
        cx.notify();
    }

    /// Asks for a conversation's messages unless already loaded/loading.
    pub fn ensure_messages(&mut self, conv: &str, cx: &mut Context<Self>) {
        let tl = self.data.timelines.entry(conv.to_string()).or_default();
        if tl.messages.is_empty() && !tl.loading {
            tl.loading = true;
            self.send(Cmd::LoadMessages { conv: conv.to_string(), older: false });
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{bump_chat, one_line};
    use crate::model::{Chat, Data};

    fn data() -> Data {
        let chat = |id: &str, ms: i64| Chat { id: id.into(), activity_ms: ms, unread: true, preview: Some("alt".into()), ..Default::default() };
        Data { chats: vec![chat("a", 10), chat("b", 20)], ..Default::default() }
    }

    #[test]
    fn a_sent_message_moves_the_chat_to_the_top() {
        let mut d = data();
        bump_chat(&mut d, "a", 30, Some("<p>Hallo  \n Welt</p>"), true);
        let a = d.chat("a").unwrap();
        assert_eq!(a.activity_ms, 30);
        assert_eq!(a.preview.as_deref(), Some("Hallo Welt"));
        assert!(!a.unread);
    }

    #[test]
    fn activity_never_goes_back() {
        let mut d = data();
        bump_chat(&mut d, "b", 5, Some("älter"), false);
        let b = d.chat("b").unwrap();
        assert_eq!(b.activity_ms, 20);
        assert_eq!(b.preview.as_deref(), Some("alt"));
        bump_chat(&mut d, "gibt-es-nicht", 99, None, true);
    }

    #[test]
    fn previews_are_one_line() {
        assert_eq!(one_line("a\n\n b"), "a b");
        assert!(one_line(&"x".repeat(300)).chars().count() <= 161);
    }
}
