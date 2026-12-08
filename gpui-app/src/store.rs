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
        self.data.timelines.entry(conv.clone()).or_default().messages.push(msg);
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
            Event::Chats(c) => d.chats = c,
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
                let tl = d.timelines.entry(m.conv.clone()).or_default();
                match tl.messages.iter_mut().find(|x| x.id == m.id) {
                    Some(x) => *x = m,
                    None => tl.messages.push(m),
                }
            }
            Event::SendResult { conv, local_id, result } => {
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
