//! Conversation pane: 1:1/group chat, channel (posts list) and channel
//! thread. One view; the channel switches between posts and a thread
//! internally ("‹ Zurück zu Beiträgen").
//!
//! The timeline is a virtualised `list()` over `Row`s (day separators,
//! "last read" line, messages, posts). Rows are rebuilt whenever the store
//! changes and diffed against the previous ones, so only changed rows are
//! re-measured and prepending older history keeps the scroll position.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::component::{Sizable, spinner::Spinner};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::{Timestamp, civil::Date, tz::TimeZone};

use crate::engine::Cmd;
use crate::model::*;
use crate::store::{Store, StoreEvent};
use crate::theme::{self, c};
use crate::ui::composer::{Composer, ComposerEvent};
use crate::ui::emoji;
use crate::ui::widgets::{avatar, clock, dot, ghost_button, presence_color, presence_label, short_time};
use crate::ui::workspace::Workspace;

/// Consecutive messages of one sender closer than this share a header.
const GROUP_MS: i64 = 5 * 60_000;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Mode {
    Chat,
    Posts,
    Thread(String),
}

enum Kind {
    Day(String),
    Unread,
    /// A chat message (index into the timeline).
    Msg { ix: usize, grouped: bool },
    /// A channel root post in the posts list.
    Post { ix: usize, replies: u32, last: Option<usize> },
    /// The root post at the top of a thread.
    Root { ix: usize },
    Reply { ix: usize },
    Loading,
}

struct Row {
    kind: Kind,
    /// Identity (for diffing) and content signature (for re-measuring).
    key: u64,
    sig: u64,
}

fn hash<T: Hash>(v: T) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

fn msg_sig(m: &Message, extra: u64) -> u64 {
    let mut h = DefaultHasher::new();
    (&m.id, m.html.len(), m.edited, m.deleted, m.send_state as u8, m.reply_count, extra).hash(&mut h);
    for r in &m.reactions {
        (&r.emoji, r.count, r.mine).hash(&mut h);
    }
    m.attachments.len().hash(&mut h);
    if !m.cards.is_empty() {
        (m.cards.len(), super::cards::epoch()).hash(&mut h);
    }
    h.finish()
}

fn date_of(ms: i64) -> Option<Date> {
    let ts = Timestamp::from_millisecond(ms).ok()?;
    Some(ts.to_zoned_datetime(TimeZone::system()).date())
}

/// "Heute", "Gestern", else "Montag, 8. Dezember" (with the year if not this one).
fn day_label(ms: i64) -> String {
    const DAYS: [&str; 7] = ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"];
    const MONTHS: [&str; 12] = [
        "Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November",
        "Dezember",
    ];
    let Some(d) = date_of(ms) else { return String::new() };
    let Some(today) = date_of(Timestamp::now().as_millisecond()) else { return String::new() };
    match (today - d).get_days() {
        0 => "Heute".into(),
        1 => "Gestern".into(),
        _ => {
            let wd = DAYS[d.weekday().to_monday_zero_offset() as usize % 7];
            let mo = MONTHS[(d.month() as usize).saturating_sub(1) % 12];
            if d.year() == today.year() {
                format!("{wd}, {}. {mo}", d.day())
            } else {
                format!("{wd}, {}. {mo} {}", d.day(), d.year())
            }
        }
    }
}

/// "12:06" today, else "gestern 12:06" / "8.12. 12:06".
fn stamp(ms: i64) -> String {
    let s = short_time(ms);
    if s.contains(':') { s } else { format!("{s} {}", clock(ms)) }
}

/// Plain text of an HTML snippet (tags dropped, entities for the common few).
fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                if out.chars().last().is_some_and(|c| !c.is_whitespace()) {
                    out.push(' ');
                }
            }
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").replace("&quot;", "\"")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n).collect::<String>().trim_end()) }
}

fn plural_replies(n: u32) -> String {
    if n == 1 { "1 Antwort".into() } else { format!("{n} Antworten") }
}

pub struct ChatView {
    /// Inside another view (meeting side panel): no header.
    embedded: bool,
    /// The conversation id (chat thread or channel).
    conv: ConvId,
    team: Option<String>,
    mode: Mode,
    store: Entity<Store>,
    _ws: WeakEntity<Workspace>,
    list: ListState,
    rows: Vec<Row>,
    composer: Entity<Composer>,
    _composer_sub: Subscription,
    /// Timeline length when older history was last requested.
    older_req: Option<usize>,
    /// The composer's placeholder has the conversation's name.
    named: bool,
    _subs: Vec<Subscription>,
    /// `cards::epoch()` the rows were measured at.
    cards_epoch: u64,
}

impl ChatView {
    /// Hides the header, for use inside another view.
    pub fn embedded(mut self) -> Self {
        self.embedded = true;
        self
    }

    pub fn new(item: PaneItem, store: Entity<Store>, ws: WeakEntity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (conv, team, mode) = match &item {
            PaneItem::Chat(id) => (id.clone(), None, Mode::Chat),
            PaneItem::Channel { team, channel, thread } => (
                channel.clone(),
                Some(team.clone()),
                thread.clone().map(Mode::Thread).unwrap_or(Mode::Posts),
            ),
            _ => (String::new(), None, Mode::Chat),
        };
        let mut subs = vec![cx.observe_in(&store, window, |this, _, window, cx| {
            this.sync_rows(cx);
            if !this.named {
                let d = &this.store.read(cx).data;
                let name = match d.chat(&this.conv) {
                    Some(ch) => Some(ch.name.clone()),
                    None => d.channel(&this.conv).map(|(_, ch)| ch.name.clone()),
                };
                if let Some(name) = name {
                    this.named = true;
                    this.composer.update(cx, |c, cx| c.set_target(&name, window, cx));
                }
            }
            cx.notify();
        })];
        {
            let conv = conv.clone();
            subs.push(cx.subscribe(&store, move |this, store, ev: &StoreEvent, cx| {
                if let StoreEvent::Changed(convs) = ev {
                    if convs.contains(&conv) {
                        this.older_req = None;
                        store.read(cx).send(Cmd::LoadMessages { conv: conv.clone(), older: false });
                    }
                }
            }));
        }

        let list = ListState::new(0, ListAlignment::Bottom, px(400.));
        list.set_follow_mode(FollowMode::Tail);
        let weak = cx.entity().downgrade();
        list.set_scroll_handler(move |ev, _window, app| {
            if ev.visible_range.start == 0 {
                let weak = weak.clone();
                app.defer(move |cx| {
                    weak.update(cx, |this, cx| this.maybe_load_older(cx)).ok();
                });
            }
        });

        if !conv.is_empty() {
            store.update(cx, |s, cx| {
                s.ensure_messages(&conv, cx);
                if let Some(chat) = s.data.chats.iter_mut().find(|c| c.id == conv) {
                    chat.unread = false;
                }
                s.send(Cmd::MarkRead { conv: conv.clone() });
                if let Some(peer) = s.data.chat(&conv).and_then(|c| c.peer.clone()) {
                    if !s.data.presence.contains_key(&peer) {
                        s.send(Cmd::LoadPresence { mris: vec![peer] });
                    }
                }
            });
        }

        let (composer, composer_sub) = Self::make_composer(&conv, &mode, &store, &list, window, cx);
        composer.update(cx, |c, cx| c.focus(window, cx));
        let mut this = Self {
            embedded: false,
            conv,
            team,
            mode,
            store,
            _ws: ws,
            list,
            rows: Vec::new(),
            composer,
            _composer_sub: composer_sub,
            older_req: None,
            named: false,
            cards_epoch: 0,
            _subs: subs,
        };
        this.sync_rows(cx);
        this
    }

    fn make_composer(
        conv: &str,
        mode: &Mode,
        store: &Entity<Store>,
        list: &ListState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<Composer>, Subscription) {
        let d = &store.read(cx).data;
        let name = match d.chat(conv) {
            Some(ch) => ch.name.clone(),
            None => d.channel(conv).map(|(_, ch)| ch.name.clone()).unwrap_or_default(),
        };
        let reply_to = match mode {
            Mode::Thread(root) => Some(root.clone()),
            _ => None,
        };
        let (conv, store) = (conv.to_string(), store.clone());
        let composer = cx.new(|cx| Composer::new(conv, reply_to, &name, store, window, cx));
        let list = list.clone();
        let sub = cx.subscribe(&composer, move |_, _, _: &ComposerEvent, _| list.scroll_to_end());
        (composer, sub)
    }

    fn set_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = mode;
        self.named = false;
        let (composer, sub) = Self::make_composer(&self.conv, &self.mode, &self.store, &self.list, window, cx);
        composer.update(cx, |c, cx| c.focus(window, cx));
        self.composer = composer;
        self._composer_sub = sub;
        self.rows.clear();
        self.list.reset(0);
        self.list.scroll_to_end();
        self.sync_rows(cx);
        cx.notify();
    }

    fn maybe_load_older(&mut self, cx: &mut Context<Self>) {
        let s = self.store.read(cx);
        let Some(tl) = s.data.timelines.get(&self.conv) else { return };
        let len = tl.messages.len();
        if tl.has_more && !tl.loading && len > 0 && self.older_req != Some(len) {
            self.older_req = Some(len);
            s.send(Cmd::LoadMessages { conv: self.conv.clone(), older: true });
            self.sync_rows(cx);
            cx.notify();
        }
    }

    /// Rebuilds the rows from the timeline and updates the list state with
    /// the minimal splice / re-measure.
    fn sync_rows(&mut self, cx: &mut Context<Self>) {
        let rows = self.build_rows(cx);
        let old = &self.rows;
        let p = old.iter().zip(&rows).take_while(|(a, b)| a.key == b.key).count();
        let s = old[p..]
            .iter()
            .rev()
            .zip(rows[p..].iter().rev())
            .take_while(|(a, b)| a.key == b.key)
            .count();
        let old_mid = p..old.len() - s;
        let new_mid = rows.len() - s - p;
        if !old_mid.is_empty() || new_mid > 0 {
            self.list.splice(old_mid, new_mid);
        }
        for i in 0..p {
            if old[i].sig != rows[i].sig {
                self.list.remeasure_items(i..i + 1);
            }
        }
        for k in 0..s {
            let (o, n) = (old.len() - s + k, rows.len() - s + k);
            if old[o].sig != rows[n].sig {
                self.list.remeasure_items(n..n + 1);
            }
        }
        self.rows = rows;
    }

    fn build_rows(&self, cx: &App) -> Vec<Row> {
        let d = &self.store.read(cx).data;
        let Some(tl) = d.timelines.get(&self.conv) else { return Vec::new() };
        let msgs = &tl.messages;
        let mut rows = Vec::new();
        if self.older_req.is_some_and(|n| n == msgs.len()) {
            rows.push(Row { kind: Kind::Loading, key: hash("loading"), sig: 0 });
        }
        match &self.mode {
            Mode::Chat => {
                let mut prev: Option<&Message> = None;
                let mut prev_day: Option<Date> = None;
                for (ix, m) in msgs.iter().enumerate() {
                    let day = date_of(m.time_ms);
                    let mut broke = false;
                    if day != prev_day {
                        rows.push(Row { kind: Kind::Day(day_label(m.time_ms)), key: hash(("day", day.map(|d| d.to_string()))), sig: hash(day_label(m.time_ms)) });
                        prev_day = day;
                        broke = true;
                    }
                    if tl.first_unread.as_deref() == Some(m.id.as_str()) {
                        rows.push(Row { kind: Kind::Unread, key: hash("unread"), sig: 0 });
                        broke = true;
                    }
                    let grouped = !broke
                        && !m.system
                        && prev.is_some_and(|p| {
                            !p.system
                                && !p.deleted
                                && p.sender_mri == m.sender_mri
                                && p.sender == m.sender
                                && m.time_ms >= p.time_ms
                                && m.time_ms - p.time_ms < GROUP_MS
                        });
                    rows.push(Row { kind: Kind::Msg { ix, grouped }, key: hash(&m.id), sig: msg_sig(m, grouped as u64) });
                    prev = Some(m);
                }
            }
            Mode::Posts => {
                let mut replies: std::collections::HashMap<&str, (u32, usize)> = Default::default();
                for (ix, m) in msgs.iter().enumerate() {
                    if let Some(r) = &m.root_id {
                        let e = replies.entry(r.as_str()).or_insert((0, ix));
                        e.0 += 1;
                        e.1 = ix;
                    }
                }
                for (ix, m) in msgs.iter().enumerate().filter(|(_, m)| m.root_id.is_none()) {
                    let (n, last) = replies.get(m.id.as_str()).copied().unwrap_or((0, 0));
                    let count = n.max(m.reply_count);
                    let last = (n > 0).then_some(last);
                    let extra = hash((count, last.and_then(|l| msgs.get(l)).map(|l| (&l.id, l.html.len()))));
                    rows.push(Row { kind: Kind::Post { ix, replies: count, last }, key: hash(&m.id), sig: msg_sig(m, extra) });
                }
            }
            Mode::Thread(root) => {
                for (ix, m) in msgs.iter().enumerate() {
                    if m.id == *root {
                        rows.insert(0, Row { kind: Kind::Root { ix }, key: hash(&m.id), sig: msg_sig(m, 0) });
                    } else if m.root_id.as_deref() == Some(root.as_str()) {
                        rows.push(Row { kind: Kind::Reply { ix }, key: hash(&m.id), sig: msg_sig(m, 0) });
                    }
                }
            }
        }
        rows
    }

    fn toggle_reaction(&mut self, msg_id: String, emoji: String, cx: &mut Context<Self>) {
        let conv = self.conv.clone();
        let mut on = true;
        // Teams reacts by key ("like"); a chip already knows its key.
        let mut key = emoji::key_of(&emoji).unwrap_or_else(|| emoji.clone());
        self.store.update(cx, |s, cx| {
            if let Some(m) = s
                .data
                .timelines
                .get_mut(&conv)
                .and_then(|tl| tl.messages.iter_mut().find(|m| m.id == msg_id))
            {
                match m.reactions.iter().position(|r| emoji::same(&r.emoji, &emoji)) {
                    Some(i) => {
                        let r = &mut m.reactions[i];
                        if !r.key.is_empty() {
                            key = r.key.clone();
                        }
                        on = !r.mine;
                        r.mine = on;
                        if on {
                            r.count += 1;
                        } else {
                            r.count = r.count.saturating_sub(1);
                        }
                        if r.count == 0 {
                            m.reactions.remove(i);
                        }
                    }
                    None => m.reactions.push(Reaction { key: key.clone(), emoji: emoji.clone(), count: 1, mine: true }),
                }
            }
            s.send(Cmd::React { conv, message_id: msg_id, emoji: key, on });
            cx.notify();
        });
    }

    fn scroll_page(&mut self, dir: f32) {
        let h = self.list.viewport_bounds().size.height;
        self.list.scroll_by(h * 0.9 * dir);
    }

    // ----- rendering -----

    fn header(&self, cx: &mut Context<Self>) -> Div {
        let d = &self.store.read(cx).data;
        let bar = || {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(16.))
                .py(px(10.))
                .border_b_1()
                .border_color(c::border_soft())
        };
        let title = |t: String| div().font_weight(FontWeight::SEMIBOLD).text_size(px(14.)).child(t);
        let muted = |t: String| div().text_size(px(theme::TEXT_SM)).text_color(c::text_faint()).child(t);
        match &self.mode {
            Mode::Chat => {
                let chat = d.chat(&self.conv);
                let name = chat.map(|c| c.name.clone()).unwrap_or_else(|| self.conv.clone());
                let sub: Option<AnyElement> = match chat {
                    Some(ch) if ch.is_group => Some(
                        muted(match ch.member_count {
                            Some(n) => format!("{n} Personen").into(),
                            None => "Gruppenchat".into(),
                        })
                        .into_any_element(),
                    ),
                    Some(ch) => ch.peer.as_ref().and_then(|p| d.presence.get(p)).map(|p| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_size(px(theme::TEXT_SM))
                            .text_color(c::text_faint())
                            .child(dot(presence_color(p.availability), 7.))
                            .child(presence_label(p.availability))
                            .into_any_element()
                    }),
                    None => None,
                };
                bar()
                    .child(title(name))
                    .children(sub)
                    .child(
                        div()
                            .ml_auto()
                            .flex()
                            .gap(px(6.))
                            .text_size(px(theme::TEXT_SM))
                            .child(ghost_button("call", "Anrufen").on_click({
                                let (store, conv) = (self.store.clone(), self.conv.clone());
                                move |_, _, cx| crate::ui::call::start_call(&store, &conv, cx)
                            }))
                            .child(ghost_button("files", "Dateien")),
                    )
            }
            Mode::Posts => {
                let (team, ch) = self.team_channel_names(d);
                let n = d
                    .timelines
                    .get(&self.conv)
                    .map(|t| t.messages.iter().filter(|m| m.root_id.is_none()).count())
                    .unwrap_or(0);
                bar().child(title(format!("{team} › {ch}"))).child(muted(format!("{n} Beiträge")))
            }
            Mode::Thread(root) => {
                let (team, _) = self.team_channel_names(d);
                let tl = d.timelines.get(&self.conv);
                let root_msg = tl.and_then(|t| t.messages.iter().find(|m| m.id == *root));
                let heading = root_msg
                    .map(|m| match &m.subject {
                        Some(s) if !s.is_empty() => s.clone(),
                        _ => truncate(&Self::plain(m), 48),
                    })
                    .unwrap_or_default();
                let replies = tl.map(|t| t.messages.iter().filter(|m| m.root_id.as_deref() == Some(root.as_str())).count()).unwrap_or(0);
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(16.))
                    .py(px(10.))
                    .border_b_1()
                    .border_color(c::border_soft())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(title(format!("Thread: {heading}")))
                            .child(muted(format!("Team {team} · {}", plural_replies(replies as u32)))),
                    )
                    .child(
                        div()
                            .id("back")
                            .flex_none()
                            .cursor_pointer()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(c::link())
                            .hover(|s| s.text_color(c::text()))
                            .child("‹ Zurück zu Beiträgen")
                            .on_click(cx.listener(|this, _, window, cx| this.set_mode(Mode::Posts, window, cx))),
                    )
            }
        }
    }

    fn team_channel_names(&self, d: &Data) -> (String, String) {
        if let Some((t, ch)) = d.channel(&self.conv) {
            return (t.name.clone(), ch.name.clone());
        }
        let team = self
            .team
            .as_ref()
            .and_then(|id| d.teams.iter().find(|t| &t.id == id))
            .map(|t| t.name.clone())
            .unwrap_or_default();
        (team, String::new())
    }

    fn message(&self, ix: usize, cx: &App) -> Option<Message> {
        self.store.read(cx).data.timelines.get(&self.conv)?.messages.get(ix).cloned()
    }

    fn reactions(&self, m: &Message, cx: &mut Context<Self>) -> Option<Div> {
        if m.reactions.is_empty() {
            return None;
        }
        Some(
            div().mt(px(4.)).flex().flex_wrap().gap(px(4.)).children(m.reactions.iter().enumerate().map(|(i, r)| {
                let (id, emoji) = (m.id.clone(), r.emoji.clone());
                let chip = div()
                    .id(SharedString::from(format!("re-{}-{i}", m.id)))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(8.))
                    .py(px(1.))
                    .rounded(px(10.))
                    .border_1()
                    .text_size(px(theme::TEXT_XS))
                    .cursor_pointer()
                    .child(emoji::image(&r.emoji, 16., cx))
                    .child(r.count.to_string())
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_reaction(id.clone(), emoji.clone(), cx)));
                if r.mine {
                    chip.border_color(c::accent()).bg(rgba(0x7C9CFF26)).text_color(c::accent())
                } else {
                    chip.border_color(rgb(0x2A2E36)).text_color(c::text_muted()).hover(|s| s.bg(c::hover()))
                }
            })),
        )
    }

    /// The hover bar at a message's top right: the six quick reactions and
    /// "Kopieren". Shown only while the pointer is over the message (the
    /// `group` of the row).
    fn action_bar(&self, m: &Message, group: &str, cx: &mut Context<Self>) -> Div {
        let btn = |id: String| {
            div()
                .id(SharedString::from(id))
                .flex()
                .items_center()
                .justify_center()
                .h(px(24.))
                .min_w(px(24.))
                .px(px(3.))
                .rounded(px(4.))
                .cursor_pointer()
                .hover(|s| s.bg(c::hover()))
        };
        let mut bar = div()
            .absolute()
            .top(px(2.))
            .right(px(8.))
            .flex()
            .items_center()
            .gap(px(1.))
            .p(px(2.))
            .rounded(px(6.))
            .border_1()
            .border_color(c::border_strong())
            .bg(c::surface())
            .shadow_sm()
            .invisible()
            .group_hover(SharedString::from(group.to_string()), |s| s.visible());
        for (key, unicode) in emoji::QUICK {
            let (id, uni) = (m.id.clone(), unicode.to_string());
            bar = bar.child(
                btn(format!("act-{key}-{}", m.id))
                    .child(emoji::image(key, 18., cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_reaction(id.clone(), uni.clone(), cx);
                    })),
            );
        }
        let html = m.html.clone();
        bar.child(div().w(px(1.)).h(px(16.)).mx(px(3.)).bg(c::border()))
            .child(
                btn(format!("act-copy-{}", m.id))
                    .px(px(6.))
                    .text_size(px(theme::TEXT_XS))
                    .text_color(c::text_muted())
                    .child("Kopieren")
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.stop_propagation();
                        cx.write_to_clipboard(ClipboardItem::new_string(crate::html::plain_text(&html)));
                    })),
            )
    }

    /// The message as one line of text (a card-only message: its card's first text).
    fn plain(m: &Message) -> String {
        let t = strip_tags(&m.html);
        if t.trim().is_empty() && !m.cards.is_empty() {
            super::cards::preview(&m.cards)
        } else {
            t
        }
    }

    fn actionable(m: &Message) -> bool {
        !m.deleted && !m.system && m.send_state == SendState::Sent
    }

    /// Body, attachments and reactions of a message.
    fn content(&self, m: &Message, cx: &mut Context<Self>) -> Div {
        let body: AnyElement = if m.deleted {
            div().italic().text_color(c::text_faint()).child("Diese Nachricht wurde gelöscht.").into_any_element()
        } else {
            crate::html::render(&m.html, cx)
        };
        let mut col = div().flex().flex_col().min_w_0();
        if m.deleted || !super::cards::body_is_placeholder(m) {
            col = col.child(div().min_w_0().child(body));
        }
        if m.edited && !m.deleted {
            col = col.child(div().text_size(px(theme::TEXT_XS)).text_color(c::text_faint()).child("(bearbeitet)"));
        }
        if !m.deleted {
            if let Some(cards) = super::cards::render(m, cx) {
                col = col.child(cards);
            }
            for a in &m.attachments {
                col = col.child(
                    div()
                        .mt(px(4.))
                        .self_start()
                        .px(px(8.))
                        .py(px(3.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(c::border())
                        .bg(c::surface())
                        .text_size(px(theme::TEXT_SM))
                        .text_color(c::link())
                        .child(format!("Datei: {}", a.name)),
                );
            }
        }
        col.children(self.reactions(m, cx))
    }

    /// "Name  12:06  sendet …"
    fn byline(&self, m: &Message) -> Div {
        let mut line = div()
            .flex()
            .items_baseline()
            .gap(px(8.))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(m.sender.clone()))
            .child(div().text_size(px(theme::TEXT_XS)).text_color(c::text_faint()).child(clock(m.time_ms)));
        if m.importance_high {
            line = line.child(div().text_size(px(theme::TEXT_XS)).text_color(c::danger()).child("Wichtig"));
        }
        match m.send_state {
            SendState::Sending => {
                line = line.child(div().text_size(px(theme::TEXT_XS)).text_color(c::text_faint()).child("sendet …"))
            }
            SendState::Failed => {
                line = line.child(div().text_size(px(theme::TEXT_XS)).text_color(c::danger()).child("Fehlgeschlagen"))
            }
            SendState::Sent => {}
        }
        line
    }

    fn msg_row(&self, m: &Message, grouped: bool, cx: &mut Context<Self>) -> AnyElement {
        if m.system {
            return div()
                .py(px(6.))
                .flex()
                .justify_center()
                .text_size(px(theme::TEXT_SM))
                .text_color(c::text_faint())
                .child(strip_tags(&m.html))
                .into_any_element();
        }
        let group = format!("row-{}", m.id);
        let mut row = div()
            .relative()
            .group(SharedString::from(group.clone()))
            .flex()
            .gap(px(10.))
            .px(px(8.))
            .py(px(if grouped { 2. } else { 6. }))
            .rounded(px(6.));
        if m.mine {
            row = row.bg(c::mine());
        }
        let bar = Self::actionable(m).then(|| self.action_bar(m, &group, cx));
        let lead = if grouped { div().flex_none().w(px(28.)) } else { avatar(&m.sender, 28., false) };
        row.child(lead)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(!grouped, |d| d.child(self.byline(m)))
                    .when(grouped && m.send_state != SendState::Sent, |d| d.child(self.byline(m)))
                    .child(self.content(m, cx)),
            )
            .children(bar)
            .into_any_element()
    }

    fn post_card(&self, m: &Message, replies: u32, last: Option<Message>, cx: &mut Context<Self>) -> AnyElement {
        let root = m.id.clone();
        let group = format!("row-{}", m.id);
        let bar = Self::actionable(m).then(|| self.action_bar(m, &group, cx));
        let mut card = div()
            .id(SharedString::from(format!("post-{}", m.id)))
            .relative()
            .group(SharedString::from(group))
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(8.))
            .border_1()
            .border_color(c::border())
            .bg(if m.mine { c::mine() } else { c::surface() })
            .cursor_pointer()
            .hover(|s| s.border_color(c::border_strong()))
            .on_click(cx.listener(move |this, _, window, cx| this.set_mode(Mode::Thread(root.clone()), window, cx)))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(avatar(&m.sender, 28., false))
                    .child(
                        div().flex_1().min_w_0().child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap(px(8.))
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(m.sender.clone()))
                                .child(div().text_size(px(theme::TEXT_XS)).text_color(c::text_faint()).child(stamp(m.time_ms))),
                        ),
                    ),
            );
        if let Some(s) = m.subject.as_ref().filter(|s| !s.is_empty()) {
            card = card.child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(14.)).child(s.clone()));
        }
        card = card.child(self.content(m, cx));
        let mut foot = div().flex().items_center().gap(px(8.)).text_size(px(theme::TEXT_SM));
        foot = foot.child(
            div()
                .flex_none()
                .text_color(c::link())
                .child(if replies == 0 { "Antworten".to_string() } else { plural_replies(replies) }),
        );
        if let Some(l) = last {
            foot = foot.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_color(c::text_faint())
                    .child(format!("{}: {} · {}", l.sender, truncate(&Self::plain(&l), 90), stamp(l.time_ms))),
            );
        }
        card.child(foot).children(bar).into_any_element()
    }

    /// Thread entries: no avatars; replies indented 12px with a 2px rule.
    fn thread_row(&self, m: &Message, reply: bool, cx: &mut Context<Self>) -> AnyElement {
        let group = format!("row-{}", m.id);
        let bar = Self::actionable(m).then(|| self.action_bar(m, &group, cx));
        div()
            .relative()
            .group(SharedString::from(group))
            .when(reply, |d| d.pl(px(12.)).border_l_2().border_color(rgb(0x2A2E36)))
            .child(self.byline(m))
            .child(self.content(m, cx))
            .children(bar)
            .into_any_element()
    }

    fn render_row(&mut self, ix: usize, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.rows.get(ix) else { return div().into_any_element() };
        let el: AnyElement = match &row.kind {
            Kind::Day(label) => div()
                .flex()
                .items_center()
                .gap(px(10.))
                .mt(px(4.))
                .mb(px(8.))
                .text_size(px(theme::TEXT_XS))
                .text_color(c::text_faint())
                .child(div().flex_1().h(px(1.)).bg(c::border()))
                .child(label.clone())
                .child(div().flex_1().h(px(1.)).bg(c::border()))
                .into_any_element(),
            Kind::Unread => div()
                .flex()
                .items_center()
                .gap(px(10.))
                .my(px(6.))
                .text_size(px(theme::TEXT_XS))
                .text_color(c::accent())
                .child(div().flex_1().h(px(1.)).bg(c::accent()))
                .child("Zuletzt gelesen")
                .child(div().flex_1().h(px(1.)).bg(c::accent()))
                .into_any_element(),
            Kind::Loading => div()
                .py(px(8.))
                .flex()
                .justify_center()
                .child(Spinner::new().small().color(c::text_faint()))
                .into_any_element(),
            Kind::Msg { ix, grouped } => {
                let grouped = *grouped;
                match self.message(*ix, cx) {
                    Some(m) => self.msg_row(&m, grouped, cx),
                    None => div().into_any_element(),
                }
            }
            Kind::Post { ix, replies, last } => {
                let (ix, replies, last) = (*ix, *replies, *last);
                match self.message(ix, cx) {
                    Some(m) => {
                        let last = last.and_then(|l| self.message(l, cx));
                        self.post_card(&m, replies, last, cx)
                    }
                    None => div().into_any_element(),
                }
            }
            Kind::Root { ix } | Kind::Reply { ix } => {
                let reply = matches!(row.kind, Kind::Reply { .. });
                match self.message(*ix, cx) {
                    Some(m) => self.thread_row(&m, reply, cx),
                    None => div().into_any_element(),
                }
            }
        };
        let thread = matches!(self.mode, Mode::Thread(_));
        div().w_full().px(px(16.)).pb(px(if thread { 10. } else { 2. })).child(el).into_any_element()
    }
}

impl Render for ChatView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let epoch = super::cards::epoch();
        if epoch != self.cards_epoch {
            // A card toggled something: its row changed height.
            self.cards_epoch = epoch;
            self.sync_rows(cx);
        }
        let loading = self.store.read(cx).data.timelines.get(&self.conv).is_none_or(|t| t.loading);
        let body: AnyElement = if self.rows.is_empty() {
            let (spin, text) = if loading {
                (true, "Lade Nachrichten …")
            } else {
                (false, match self.mode {
                    Mode::Chat => "Noch keine Nachrichten",
                    Mode::Posts => "Noch keine Beiträge",
                    Mode::Thread(_) => "Beitrag nicht gefunden",
                })
            };
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .text_size(px(theme::TEXT_SM))
                .text_color(c::text_faint())
                .when(spin, |d| d.child(Spinner::new().small().color(c::text_faint())))
                .child(text)
                .into_any_element()
        } else {
            div()
                .size_full()
                .relative()
                .child(
                    list(self.list.clone(), cx.processor(|this, ix, window, cx| this.render_row(ix, window, cx)))
                        .size_full(),
                )
                .child(
                    Scrollbar::vertical(&self.list).mode(ScrollbarMode::Always).styles(|s| {
                        s.thumb(|t| t.bg(c::text_faint()).width(px(6.)).radius(px(3.)))
                            .thumb_hover(|t| t.bg(c::text_muted()))
                            .thumb_active(|t| t.bg(c::text()))
                            .track(|t| t.bg(gpui_kit::transparent_black()))
                    }),
                )
                .into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .min_w_0()
            .bg(c::bg())
            .text_color(c::text())
            .text_size(px(theme::TEXT))
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                let m = &ev.keystroke.modifiers;
                if m.control || m.alt || m.platform || m.shift {
                    return;
                }
                match ev.keystroke.key.as_str() {
                    "pageup" => this.scroll_page(-1.),
                    "pagedown" => this.scroll_page(1.),
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .when(!self.embedded, |d| d.child(self.header(cx)))
            .child(div().flex_1().min_h_0().pt(px(12.)).child(body))
            .child(self.composer.clone())
    }
}
