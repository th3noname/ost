//! The sidebar (272 px): chat list grouped into Angeheftet / Zuletzt (every
//! chat, newest activity first; unread ones in bold with a dot) with an
//! Alle/Ungelesen filter, or the team tree with channels.
//! The rows are virtualised; every row of a kind has one fixed height and
//! single-line, truncated texts (so rows never overdraw their neighbours).

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::component::{VirtualListScrollHandle, v_virtual_list};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::engine::Cmd;
use crate::model::*;
use crate::store::Store;
use crate::theme::{self, c};
use crate::ui::widgets;
use crate::ui::workspace::Workspace;

const ROW_H: f32 = 48.;
const LABEL_H: f32 = 30.;
const TEAM_H: f32 = 38.;
const CHANNEL_H: f32 = 30.;
/// The two text lines of a chat row (their sum fits `ROW_H`).
const NAME_H: f32 = 20.;
const PREVIEW_H: f32 = 17.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SidebarMode {
    #[default]
    Chats,
    Teams,
}

#[derive(Clone)]
enum Row {
    Label(&'static str),
    Chat(Chat),
    /// A channel in the chat list (pinned / unread), named "Team › Kanal".
    Channel { team: String, team_name: String, ch: Channel },
    Team { team: Team, collapsed: bool },
    TeamChannel { team: String, ch: Channel },
    Empty(&'static str),
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Row::Label(_) => LABEL_H,
            Row::Chat(_) | Row::Channel { .. } => ROW_H,
            Row::Team { .. } => TEAM_H,
            Row::TeamChannel { .. } => CHANNEL_H,
            Row::Empty(_) => 60.,
        }
    }
}

/// Whether two items show the same conversation (a thread view of a channel
/// counts as that channel).
pub fn same_target(a: &PaneItem, b: &PaneItem) -> bool {
    match (a, b) {
        (PaneItem::Channel { channel: x, .. }, PaneItem::Channel { channel: y, .. }) => x == y,
        _ => a == b,
    }
}

/// The chat list in display order: pinned, then recent. Each entry is
/// the item to open and whether it is unread.
pub fn ordered_items(d: &Data, unread_only: bool) -> Vec<(PaneItem, bool)> {
    chat_rows(d, unread_only)
        .into_iter()
        .filter_map(|r| match r {
            Row::Chat(ch) => Some((PaneItem::Chat(ch.id.clone()), ch.unread)),
            Row::Channel { team, ch, .. } => {
                Some((PaneItem::Channel { team, channel: ch.id.clone(), thread: None }, ch.unread))
            }
            _ => None,
        })
        .collect()
}

fn chat_rows(d: &Data, unread_only: bool) -> Vec<Row> {
    let keep = |unread: bool| !unread_only || unread;
    let mut pinned: Vec<(i64, Row)> = Vec::new();
    let mut recent: Vec<(i64, Row)> = Vec::new();
    for ch in &d.chats {
        if !keep(ch.unread) {
            continue;
        }
        let row = (ch.activity_ms, Row::Chat(ch.clone()));
        if ch.pinned {
            pinned.push(row);
        } else {
            recent.push(row);
        }
    }
    for t in &d.teams {
        for ch in &t.channels {
            if !keep(ch.unread) {
                continue;
            }
            // A channel has no activity time: unread ones go first (they have
            // news), pinned ones sort among the pinned, below the chats.
            let at = if ch.unread { i64::MAX } else { i64::MIN };
            let row = (at, Row::Channel { team: t.id.clone(), team_name: t.name.clone(), ch: ch.clone() });
            if ch.pinned {
                pinned.push(row);
            } else if ch.unread && !ch.muted {
                recent.push(row);
            }
        }
    }
    let mut out = Vec::new();
    for (label, mut list) in [("Angeheftet", pinned), ("Zuletzt", recent)] {
        if list.is_empty() {
            continue;
        }
        // Stable: equal times keep the list's order.
        list.sort_by(|a, b| b.0.cmp(&a.0));
        out.push(Row::Label(label));
        out.extend(list.into_iter().map(|(_, r)| r));
    }
    if out.is_empty() {
        out.push(Row::Empty(if unread_only { "Nichts Ungelesenes" } else { "Keine Chats" }));
    }
    out
}

fn team_rows(d: &Data, collapsed: &HashSet<String>) -> Vec<Row> {
    let mut out = Vec::new();
    let mut teams: Vec<&Team> = d.teams.iter().collect();
    teams.sort_by_key(|t| !t.pinned);
    for t in teams {
        let is_collapsed = collapsed.contains(&t.id);
        out.push(Row::Team { team: t.clone(), collapsed: is_collapsed });
        if !is_collapsed {
            out.extend(t.channels.iter().map(|ch| Row::TeamChannel { team: t.id.clone(), ch: ch.clone() }));
        }
    }
    if out.is_empty() {
        out.push(Row::Empty("Keine Teams"));
    }
    out
}

pub struct SidebarView {
    store: Entity<Store>,
    ws: WeakEntity<Workspace>,
    mode: SidebarMode,
    unread_only: bool,
    collapsed: HashSet<String>,
    selected: Option<PaneItem>,
    scroll: VirtualListScrollHandle,
    rows: Rc<Vec<Row>>,
    asked: HashSet<Mri>,
}

impl SidebarView {
    pub fn new(store: Entity<Store>, ws: WeakEntity<Workspace>, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |this, store, cx| {
            // 1:1 avatars show presence: ask for the peers we do not know yet.
            let d = &store.read(cx).data;
            let missing: Vec<Mri> = d
                .chats
                .iter()
                .filter_map(|c| c.peer.clone())
                .filter(|m| !d.presence.contains_key(m) && this.asked.insert(m.clone()))
                .collect();
            if !missing.is_empty() {
                store.read(cx).send(Cmd::LoadPresence { mris: missing });
            }
            cx.notify();
        })
        .detach();
        Self {
            store,
            ws,
            // OST_SIDEBAR=teams starts in teams mode (screenshots).
            mode: if std::env::var("OST_SIDEBAR").is_ok_and(|v| v == "teams") { SidebarMode::Teams } else { SidebarMode::Chats },
            unread_only: false,
            collapsed: HashSet::new(),
            selected: None,
            scroll: VirtualListScrollHandle::new(),
            rows: Rc::new(Vec::new()),
            asked: HashSet::new(),
        }
    }

    pub fn set_mode(&mut self, mode: SidebarMode, cx: &mut Context<Self>) {
        if self.mode != mode {
            self.mode = mode;
            cx.notify();
        }
    }

    pub fn mode(&self) -> SidebarMode {
        self.mode
    }

    pub fn set_selected(&mut self, item: Option<PaneItem>, cx: &mut Context<Self>) {
        if self.selected != item {
            self.selected = item;
            cx.notify();
        }
    }

    fn is_selected(&self, item: &PaneItem) -> bool {
        self.selected.as_ref().is_some_and(|s| same_target(s, item))
    }

    fn open(&mut self, item: PaneItem, split: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ws) = self.ws.upgrade() {
            ws.update(cx, |w, cx| w.open(item, split, window, cx));
        }
    }

    fn avatar(&self, name: &str, square: bool, peer: Option<&Mri>, cx: &App) -> Div {
        let a = widgets::avatar(name, 28., square);
        let Some(p) = peer.and_then(|m| self.store.read(cx).data.presence.get(m)) else {
            return div().flex_none().relative().size(px(28.)).child(a);
        };
        div().flex_none().relative().size(px(28.)).child(a).child(
            widgets::dot(widgets::presence_color(p.availability), 9.)
                .absolute()
                .right(px(-2.))
                .bottom(px(-2.))
                .border_2()
                .border_color(c::chrome()),
        )
    }

    fn row_shell(&self, id: impl Into<ElementId>, item: PaneItem, h: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let sel = self.is_selected(&item);
        let d = div()
            .id(id.into())
            .relative()
            .h(px(h))
            .w_full()
            .flex_none()
            .overflow_hidden()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                this.open(item.clone(), e.modifiers().control, window, cx);
            }));
        if sel {
            d.bg(c::selected()).child(div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(c::accent()))
        } else {
            d.hover(|s| s.bg(c::hover()))
        }
    }

    fn two_line(
        name: String,
        bold: bool,
        time: String,
        preview: Option<(Option<String>, String, bool)>,
        muted: bool,
    ) -> Div {
        let preview_text = preview.map(|(sender, text, system)| {
            let t = match sender {
                Some(s) if !system => format!("{s}: {text}"),
                _ => text,
            };
            Self::line(PREVIEW_H).text_size(px(theme::TEXT_SM)).text_color(c::text_muted()).when(system, |d| d.italic()).child(t)
        });
        div()
            .flex_1()
            .min_w_0()
            .h(px(NAME_H + PREVIEW_H))
            .overflow_hidden()
            .when(muted, |d| d.opacity(0.55))
            .child(
                div()
                    .flex()
                    .h(px(NAME_H))
                    .overflow_hidden()
                    .gap(px(6.))
                    .child(
                        Self::line(NAME_H)
                            .flex_1()
                            .font_weight(if bold { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                            .child(name),
                    )
                    .child(
                        div()
                            .flex_none()
                            .h(px(NAME_H))
                            .line_height(px(NAME_H))
                            .whitespace_nowrap()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(c::text_faint())
                            .child(time),
                    ),
            )
            .child(preview_text.unwrap_or_else(|| Self::line(PREVIEW_H)))
    }

    /// One text line of a fixed height: never wraps, never grows, clips
    /// with an ellipsis.
    fn line(h: f32) -> Div {
        div().w_full().min_w_0().h(px(h)).line_height(px(h)).overflow_hidden().whitespace_nowrap().text_ellipsis()
    }

    fn render_row(&mut self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.rows.get(ix).cloned() else {
            return div().into_any_element();
        };
        match row {
            Row::Label(t) => widgets::section_label(t).h(px(LABEL_H)).w_full().into_any_element(),
            Row::Empty(t) => div()
                .h(px(60.))
                .flex()
                .items_center()
                .justify_center()
                .text_color(c::text_faint())
                .text_size(px(theme::TEXT_SM))
                .child(t)
                .into_any_element(),
            Row::Chat(ch) => {
                let avatar = self.avatar(&ch.name, false, ch.peer.as_ref(), cx);
                let preview = ch.preview.clone().filter(|p| !p.trim().is_empty()).map(|p| (ch.preview_sender.clone(), p, ch.preview_system));
                let time = if ch.live_call { "jetzt".to_string() } else { widgets::short_time(ch.activity_ms) };
                self.row_shell(("chat", ix), PaneItem::Chat(ch.id.clone()), ROW_H, cx)
                    .child(avatar)
                    .child(Self::two_line(ch.name.clone(), ch.unread, time, preview, ch.muted))
                    .when(ch.unread, |d| d.child(widgets::dot(c::accent(), 7.)))
                    .when(ch.live_call, |d| d.child(widgets::live_tag()))
                    .into_any_element()
            }
            Row::Channel { team, team_name, ch } => {
                let name = format!("{team_name} › {}", ch.name);
                let item = PaneItem::Channel { team, channel: ch.id.clone(), thread: None };
                self.row_shell(("chan", ix), item, ROW_H, cx)
                    .child(widgets::avatar(&name, 28., true))
                    .child(Self::two_line(name, ch.unread, String::new(), Some((None, "Kanal".into(), false)), ch.muted))
                    .when(ch.unread, |d| d.child(widgets::dot(c::accent(), 7.)))
                    .into_any_element()
            }
            Row::Team { team, collapsed } => {
                let id = team.id.clone();
                div()
                    .id(("team", ix))
                    .h(px(TEAM_H))
                    .w_full()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(14.))
                    .cursor_pointer()
                    .hover(|s| s.bg(c::hover()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.collapsed.remove(&id) {
                            this.collapsed.insert(id.clone());
                        }
                        cx.notify();
                    }))
                    .child(div().w(px(10.)).text_size(px(theme::TEXT_XS)).text_color(c::text_faint()).child(if collapsed { "›" } else { "⌄" }))
                    .child(widgets::avatar(&team.name, 22., true))
                    .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(team.name.clone()))
                    .into_any_element()
            }
            Row::TeamChannel { team, ch } => {
                let item = PaneItem::Channel { team, channel: ch.id.clone(), thread: None };
                self.row_shell(("tch", ix), item, CHANNEL_H, cx)
                    .pl(px(48.))
                    .when(ch.muted, |d| d.opacity(0.55))
                    .child(div().flex_none().text_color(c::text_faint()).child(if ch.private { "🔒" } else { "#" }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(if ch.unread { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                            .child(ch.name.clone()),
                    )
                    .when(ch.unread, |d| d.child(widgets::dot(c::accent(), 7.)))
                    .into_any_element()
            }
        }
    }
}

impl Render for SidebarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = {
            let d = &self.store.read(cx).data;
            match self.mode {
                SidebarMode::Chats => chat_rows(d, self.unread_only),
                SidebarMode::Teams => team_rows(d, &self.collapsed),
            }
        };
        let sizes: Vec<Size<Pixels>> = rows.iter().map(|r| size(px(theme::SIDEBAR_W), px(r.height()))).collect();
        self.rows = Rc::new(rows);
        let chats = self.mode == SidebarMode::Chats;
        let unread_only = self.unread_only;

        div()
            .w(px(theme::SIDEBAR_W))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(c::border())
            .bg(c::chrome())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(14.))
                    .pt(px(12.))
                    .pb(px(8.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(if chats { "Chats & Kanäle" } else { "Teams" }))
                    .when(chats, |d| {
                        d.child(
                            div()
                                .flex()
                                .gap(px(4.))
                                .child(widgets::pill("f-unread", "Ungelesen", unread_only).on_click(cx.listener(|this, _, _, cx| {
                                    this.unread_only = true;
                                    cx.notify();
                                })))
                                .child(widgets::pill("f-all", "Alle", !unread_only).on_click(cx.listener(|this, _, _, cx| {
                                    this.unread_only = false;
                                    cx.notify();
                                }))),
                        )
                    }),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        v_virtual_list(cx.entity(), "sidebar-rows", Rc::new(sizes), |this, range, _, cx| {
                            range.map(|ix| this.render_row(ix, cx)).collect::<Vec<_>>()
                        })
                        .track_scroll(&self.scroll),
                    )
                    .child(Scrollbar::vertical(&self.scroll).mode(ScrollbarMode::Always)),
            )
    }
}
