//! Command palette (Ctrl K): chats, channels, today's meetings and
//! commands in one list. Prefixes: `>` commands, `@` people, `#`
//! channels, `/` message search.

use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::component::input::{Enter, Escape, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::model::*;
use crate::store::Store;
use crate::theme::{self, c};

const MAX_ROWS: usize = 10;

/// What a palette entry does.
#[derive(Clone, Debug)]
pub enum PaletteAction {
    Open(PaneItem),
    OpenActivity,
    OpenCalendar,
    OpenSettings,
    SignOut,
    CloseTab,
    Split,
    SetStatus(Availability),
    /// Join a running meeting.
    Join { event_id: String, url: String },
    /// Message search (not available yet).
    Search,
}

pub enum PaletteEvent {
    Close,
    Run { action: PaletteAction, split: bool },
}

impl EventEmitter<PaletteEvent> for Palette {}

#[derive(Clone)]
struct Entry {
    kind: &'static str,
    title: String,
    key: &'static str,
    action: PaletteAction,
    live: bool,
    unread: bool,
    recency: i64,
}

pub struct Palette {
    store: Entity<Store>,
    input: Entity<InputState>,
    entries: Vec<Entry>,
    selected: usize,
    focus: FocusHandle,
    scroll: ScrollHandle,
    _subs: Vec<Subscription>,
}

impl Palette {
    pub fn new(store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Suchen oder Befehl …"));
        let sub = cx.subscribe(&input, |this, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.selected = 0;
                this.refresh(cx);
            }
        });
        let obs = cx.observe(&store, |this, _, cx| this.refresh(cx));
        input.update(cx, |i, cx| i.focus(window, cx));
        let mut me = Self {
            store,
            input,
            entries: Vec::new(),
            selected: 0,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _subs: vec![sub, obs],
        };
        me.refresh(cx);
        me
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let q = self.input.read(cx).value().to_string();
        self.entries = build_entries(&self.store.read(cx).data, &q);
        self.selected = self.selected.min(self.entries.len().saturating_sub(1));
        cx.notify();
    }

    fn move_sel(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.entries.len() as isize;
        if n == 0 {
            return;
        }
        self.selected = (self.selected as isize + delta).rem_euclid(n) as usize;
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    fn confirm(&mut self, split: bool, cx: &mut Context<Self>) {
        if let Some(e) = self.entries.get(self.selected) {
            cx.emit(PaletteEvent::Run { action: e.action.clone(), split });
        }
    }
}

/// Splits the typed text into the mode prefix and the search term.
fn parse_query(q: &str) -> (Option<char>, String) {
    let q = q.trim_start();
    match q.chars().next() {
        Some(p @ ('>' | '@' | '#' | '/')) => (Some(p), q[p.len_utf8()..].trim().to_lowercase()),
        _ => (None, q.trim().to_lowercase()),
    }
}

/// Substring match scores above subsequence ("fuzzy") match; `None` = no match.
fn score(title: &str, q: &str) -> Option<i32> {
    if q.is_empty() {
        return Some(0);
    }
    let t = title.to_lowercase();
    if let Some(pos) = t.find(q) {
        let word_start = pos == 0 || t[..pos].ends_with([' ', '›', '-', ':']);
        return Some(1000 - (pos as i32).min(200) + if word_start { 100 } else { 0 });
    }
    let mut it = t.chars();
    let mut gaps = 0;
    for qc in q.chars() {
        let mut skipped = 0;
        loop {
            match it.next() {
                Some(tc) if tc == qc => break,
                Some(_) => skipped += 1,
                None => return None,
            }
        }
        gaps += skipped;
    }
    Some(500 - gaps.min(400))
}

pub fn today_range() -> (i64, i64) {
    use jiff::{Timestamp, tz::TimeZone};
    let tz = TimeZone::system();
    let today = Timestamp::now().to_zoned_datetime(tz.clone()).date();
    let ms = |d: jiff::civil::Date| d.at(0, 0, 0, 0).to_zoned_datetime(tz.clone()).map(|z| z.timestamp().as_millisecond()).unwrap_or(0);
    let tomorrow = today.tomorrow().unwrap_or(today);
    (ms(today), ms(tomorrow))
}

fn hhmm(ms: i64) -> String {
    crate::ui::widgets::clock(ms)
}

fn build_entries(d: &Data, query: &str) -> Vec<Entry> {
    let (prefix, q) = parse_query(query);
    let mut all: Vec<(i32, Entry)> = Vec::new();
    let mut add = |title: &str, e: Entry| {
        if let Some(s) = score(title, &q) {
            all.push((s, e));
        }
    };

    if prefix == Some('/') {
        return vec![Entry {
            kind: "Suche",
            title: if q.is_empty() { "Nachrichten suchen … (Text eingeben)".into() } else { format!("Nachrichten suchen: „{q}“") },
            key: "Enter",
            action: PaletteAction::Search,
            live: false,
            unread: false,
            recency: 0,
        }];
    }

    let want_chats = matches!(prefix, None | Some('@'));
    let want_channels = matches!(prefix, None | Some('#'));
    let want_events = prefix.is_none();
    let want_commands = matches!(prefix, None | Some('>'));

    if want_chats {
        for ch in &d.chats {
            if prefix == Some('@') && ch.is_group {
                continue;
            }
            add(
                &ch.name,
                Entry {
                    kind: if ch.is_group { "Chat" } else { "Person" },
                    title: ch.name.clone(),
                    key: "",
                    action: PaletteAction::Open(PaneItem::Chat(ch.id.clone())),
                    live: ch.live_call,
                    unread: ch.unread,
                    recency: ch.activity_ms,
                },
            );
        }
    }
    if want_channels {
        if prefix == Some('#') {
            for ch in d.chats.iter().filter(|c| c.is_group) {
                add(
                    &ch.name,
                    Entry {
                        kind: "Chat",
                        title: ch.name.clone(),
                        key: "",
                        action: PaletteAction::Open(PaneItem::Chat(ch.id.clone())),
                        live: ch.live_call,
                        unread: ch.unread,
                        recency: ch.activity_ms,
                    },
                );
            }
        }
        for t in &d.teams {
            for ch in &t.channels {
                let title = format!("{} › {}", t.name, ch.name);
                add(
                    &title,
                    Entry {
                        kind: "Kanal",
                        title: title.clone(),
                        key: "",
                        action: PaletteAction::Open(PaneItem::Channel { team: t.id.clone(), channel: ch.id.clone(), thread: None }),
                        live: false,
                        unread: ch.unread,
                        recency: i64::MIN / 2,
                    },
                );
            }
        }
    }
    if want_events {
        let (from, to) = today_range();
        for e in d.calendar.iter().filter(|e| !e.cancelled && e.start_ms >= from && e.start_ms < to) {
            let (title, action) = match (&e.join_url, e.live) {
                (Some(url), true) => (
                    format!("{} beitreten (läuft seit {})", e.subject, hhmm(e.start_ms)),
                    PaletteAction::Join { event_id: e.id.clone(), url: url.clone() },
                ),
                _ => (format!("{} · {}", e.subject, hhmm(e.start_ms)), PaletteAction::OpenCalendar),
            };
            add(
                &title,
                Entry { kind: "Meeting", title: title.clone(), key: "", action, live: e.live, unread: false, recency: e.start_ms },
            );
        }
    }
    if want_commands {
        let cmds: [(&str, &'static str, PaletteAction); 9] = [
            ("Aktivität öffnen", "Alt 1", PaletteAction::OpenActivity),
            ("Kalender öffnen", "Alt 4", PaletteAction::OpenCalendar),
            ("Einstellungen", "", PaletteAction::OpenSettings),
            ("Abmelden", "", PaletteAction::SignOut),
            ("Tab schließen", "Ctrl W", PaletteAction::CloseTab),
            ("Split öffnen", "Ctrl \\", PaletteAction::Split),
            ("Status setzen: Verfügbar", "", PaletteAction::SetStatus(Availability::Available)),
            ("Status setzen: Beschäftigt", "", PaletteAction::SetStatus(Availability::Busy)),
            ("Status setzen: Nicht stören", "", PaletteAction::SetStatus(Availability::DoNotDisturb)),
        ];
        for (title, key, action) in cmds {
            add(title, Entry { kind: "Befehl", title: title.into(), key, action, live: false, unread: false, recency: i64::MIN });
        }
    }

    all.sort_by(|(sa, a), (sb, b)| {
        sb.cmp(sa)
            .then(b.live.cmp(&a.live))
            .then(b.unread.cmp(&a.unread))
            .then(b.recency.cmp(&a.recency))
    });
    if q.is_empty() && prefix.is_none() {
        // Overview: a few of each kind so commands and meetings show up.
        let mut counts = std::collections::HashMap::new();
        let caps = |k: &str| match k {
            "Befehl" => 3,
            "Meeting" => 2,
            _ => 3,
        };
        all.retain(|(_, e)| {
            let n = counts.entry(e.kind).or_insert(0);
            *n += 1;
            *n <= caps(e.kind)
        });
        all.sort_by(|(_, a), (_, b)| {
            (a.kind == "Befehl").cmp(&(b.kind == "Befehl")).then(b.live.cmp(&a.live)).then(b.unread.cmp(&a.unread)).then(b.recency.cmp(&a.recency))
        });
    }
    all.into_iter().take(MAX_ROWS).map(|(_, e)| e).collect()
}

impl Focusable for Palette {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Palette {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let sel = i == self.selected;
                let key = if sel && e.key.is_empty() { "Enter" } else { e.key };
                div()
                    .id(("pal", i))
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(16.))
                    .py(px(8.))
                    .cursor_pointer()
                    .when(sel, |d| {
                        d.bg(rgb(0x232835)).child(div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(c::accent()))
                    })
                    .when(!sel, |d| d.hover(|s| s.bg(c::hover())))
                    .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                        this.selected = i;
                        this.confirm(ev.modifiers().control, cx);
                    }))
                    .child(
                        div()
                            .w(px(70.))
                            .flex_none()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(if e.live { c::live() } else { c::text_faint() })
                            .child(e.kind),
                    )
                    .child(div().flex_1().min_w_0().truncate().when(e.unread, |d| d.font_weight(FontWeight::SEMIBOLD)).child(e.title.clone()))
                    .child(
                        div()
                            .flex_none()
                            .font_family(theme::MONO)
                            .text_size(px(theme::TEXT_XS))
                            .text_color(c::text_faint())
                            .child(key),
                    )
            })
            .collect();

        div()
            .id("palette")
            .track_focus(&self.focus)
            .key_context("Palette")
            .w(px(600.))
            .max_w_full()
            .border_1()
            .border_color(rgb(0x3A3F49))
            .rounded(px(10.))
            .bg(c::surface())
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // The input handles these keys itself; take them first.
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.move_sel(-1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.move_sel(1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, a: &Enter, _, cx| {
                this.confirm(a.secondary, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                cx.emit(PaletteEvent::Close);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .border_b_1()
                    .border_color(rgb(0x2A2E36))
                    .px(px(8.))
                    .py(px(6.))
                    .font_family(theme::MONO)
                    .text_size(px(14.))
                    .child(Input::new(&self.input).appearance(false).bordered(false).focus_bordered(false)),
            )
            .child(
                div()
                    .relative()
                    .child(
                        div()
                            .id("palette-results")
                            .max_h(px(340.))
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .children(rows),
                    )
                    .child(Scrollbar::vertical(&self.scroll).mode(ScrollbarMode::Always)),
            )
            .when(self.entries.is_empty(), |d| {
                d.child(div().px(px(16.)).py(px(12.)).text_color(c::text_faint()).child("Keine Treffer"))
            })
            .child(
                div()
                    .flex()
                    .gap(px(14.))
                    .px(px(16.))
                    .py(px(8.))
                    .border_t_1()
                    .border_color(rgb(0x2A2E36))
                    .text_size(px(theme::TEXT_XS))
                    .text_color(c::text_faint())
                    .child("> Befehle")
                    .child("@ Personen")
                    .child("# Kanäle")
                    .child("/ Nachrichten suchen")
                    .child(div().ml_auto().child("Enter öffnen · Ctrl Enter im Split")),
            )
    }
}
