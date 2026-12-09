//! The root view: title bar, rail, sidebar, split panes with tabs,
//! status bar, palette overlay. Owns the pane layout and creates the
//! per-item views.

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::component::notification::Notification;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::{Icon, IconName, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::engine::Cmd;
use crate::model::*;
use crate::store::{Store, StoreEvent};
use crate::theme::{self, c};
use crate::ui::palette::{Palette, PaletteAction, PaletteEvent};
use crate::ui::sidebar::{SidebarMode, SidebarView, ordered_items, same_target};
use crate::ui::widgets;
use crate::ui::{activity::ActivityView, calendar::CalendarView, chat::ChatView, meeting::MeetingView, settings::SettingsView};

actions!(
    ost,
    [
        OpenPalette,
        ClosePalette,
        SplitCurrent,
        CloseTab,
        FocusPane1,
        FocusPane2,
        FocusPane3,
        PrevChat,
        NextChat,
        OpenActivity,
        OpenCalendar
    ]
);

const CONTEXT: &str = "Workspace";
const MAX_PANES: usize = 3;

/// Global keybindings.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-k", OpenPalette, Some(CONTEXT)),
        KeyBinding::new("ctrl-p", OpenPalette, Some(CONTEXT)),
        KeyBinding::new("ctrl-\\", SplitCurrent, Some(CONTEXT)),
        KeyBinding::new("ctrl-w", CloseTab, Some(CONTEXT)),
        KeyBinding::new("ctrl-1", FocusPane1, Some(CONTEXT)),
        KeyBinding::new("ctrl-2", FocusPane2, Some(CONTEXT)),
        KeyBinding::new("ctrl-3", FocusPane3, Some(CONTEXT)),
        KeyBinding::new("alt-up", PrevChat, Some(CONTEXT)),
        KeyBinding::new("alt-down", NextChat, Some(CONTEXT)),
        KeyBinding::new("alt-1", OpenActivity, Some(CONTEXT)),
        KeyBinding::new("alt-4", OpenCalendar, Some(CONTEXT)),
        KeyBinding::new("escape", ClosePalette, Some("Palette")),
    ]);
}

pub struct Pane {
    pub tabs: Vec<PaneItem>,
    pub active: usize,
}

impl Pane {
    pub fn current(&self) -> Option<&PaneItem> {
        self.tabs.get(self.active)
    }
}

pub struct Workspace {
    pub store: Entity<Store>,
    pub panes: Vec<Pane>,
    pub focused: usize,
    views: HashMap<PaneItem, AnyView>,
    sidebar: Entity<SidebarView>,
    login: Entity<crate::ui::login::LoginView>,
    /// The call pane last opened by itself (a call that got connected).
    last_call: Option<PaneItem>,
    palette: Option<Entity<Palette>>,
    focus: FocusHandle,
    ram_mb: Option<u64>,
    _subs: Vec<Subscription>,
    _ram_task: Task<()>,
}

/// Resident set size in MiB from /proc/self/statm (pages in field 2).
fn read_rss_mb() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: u64 = s.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * 4096 / (1024 * 1024))
}

impl Workspace {
    pub fn new(store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut subs = vec![cx.observe(&store, |_, _, cx| cx.notify())];
        subs.push(cx.subscribe_in(&store, window, |this, _, ev: &StoreEvent, window, cx| {
            if let StoreEvent::Notify { title, body, target } = ev {
                this.notify(title.clone(), body.clone(), target.clone(), window, cx);
            }
        }));
        let ws = cx.weak_entity();
        let sidebar = cx.new(|cx| SidebarView::new(store.clone(), ws, cx));
        // A call we placed or answered opens its pane by itself.
        subs.push(cx.observe_in(&store, window, |this, store, window, cx| {
            let id = store
                .read(cx)
                .data
                .meeting
                .as_ref()
                .filter(|m| m.is_call && m.phase != CallPhase::Ringing)
                .map(|m| m.id.clone());
            match id {
                Some(id) => {
                    let item = PaneItem::Meeting(id);
                    if this.last_call.as_ref() != Some(&item) {
                        this.last_call = Some(item.clone());
                        this.open(item, false, window, cx);
                    }
                }
                None => this.last_call = None,
            }
        }));
        let login = cx.new(|cx| crate::ui::login::LoginView::new(store.clone(), cx));
        let ram_task = cx.spawn(async move |this, cx| {
            loop {
                let mb = read_rss_mb();
                if this.update(cx, |w, cx| {
                    if w.ram_mb != mb {
                        w.ram_mb = mb;
                        cx.notify();
                    }
                })
                .is_err()
                {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(5)).await;
            }
        });
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            store,
            panes: vec![Pane { tabs: vec![], active: 0 }],
            focused: 0,
            views: HashMap::new(),
            sidebar,
            login,
            last_call: None,
            palette: None,
            focus,
            ram_mb: read_rss_mb(),
            _subs: subs,
            _ram_task: ram_task,
        }
    }

    /// Shows an in-app notification; clicking it opens `target`.
    fn notify(&mut self, title: String, body: String, target: Option<PaneItem>, window: &mut Window, cx: &mut Context<Self>) {
        let ws = cx.weak_entity();
        let mut n = Notification::new().title(title).message(body);
        if let Some(item) = target {
            n = n.on_click(move |_, window, cx| {
                let item = item.clone();
                ws.update(cx, |w, cx| w.open(item, false, window, cx)).ok();
            });
        }
        window.push_notification(n, cx);
    }

    /// Opens `item`: focuses its tab if a pane has it, else adds a tab to
    /// the focused pane (or, with `split`, to a new pane on the right).
    pub fn open(&mut self, item: PaneItem, split: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((p, t)) = self.find(&item) {
            if split && self.panes.len() < MAX_PANES && self.panes[p].tabs.len() > 1 {
                self.panes[p].tabs.remove(t);
                self.panes[p].active = self.panes[p].active.min(self.panes[p].tabs.len() - 1);
                self.panes.push(Pane { tabs: vec![item.clone()], active: 0 });
                self.focused = self.panes.len() - 1;
            } else {
                self.focused = p;
                self.panes[p].active = t;
            }
        } else {
            if split && self.panes.len() < MAX_PANES {
                self.panes.push(Pane { tabs: vec![], active: 0 });
                self.focused = self.panes.len() - 1;
            }
            let pane = &mut self.panes[self.focused];
            pane.tabs.push(item.clone());
            pane.active = pane.tabs.len() - 1;
        }
        self.view_for(&item, window, cx);
        cx.notify();
    }

    /// Closes the active tab of the focused pane (an empty extra pane goes).
    pub fn close_active(&mut self, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get(self.focused) else { return };
        let (p, t) = (self.focused, pane.active);
        self.close_tab(p, t, cx);
    }

    pub fn close_tab(&mut self, p: usize, t: usize, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get_mut(p) else { return };
        if t >= pane.tabs.len() {
            return;
        }
        pane.tabs.remove(t);
        if pane.active > t || pane.active >= pane.tabs.len() {
            pane.active = pane.active.saturating_sub(1).min(pane.tabs.len().saturating_sub(1));
        }
        if pane.tabs.is_empty() && self.panes.len() > 1 {
            self.panes.remove(p);
            if self.focused > p || self.focused >= self.panes.len() {
                self.focused = self.focused.saturating_sub(1).min(self.panes.len() - 1);
            }
        }
        self.gc_views();
        cx.notify();
    }

    /// Drops the views of items no pane shows any more (memory).
    fn gc_views(&mut self) {
        let open: Vec<PaneItem> = self.panes.iter().flat_map(|p| p.tabs.iter().cloned()).collect();
        self.views.retain(|k, _| open.contains(k));
    }

    fn find(&self, item: &PaneItem) -> Option<(usize, usize)> {
        self.panes
            .iter()
            .enumerate()
            .find_map(|(p, pane)| pane.tabs.iter().position(|t| t == item).map(|t| (p, t)))
    }

    /// The item of the focused pane's active tab.
    pub fn current_item(&self) -> Option<PaneItem> {
        self.panes.get(self.focused).and_then(|p| p.current().cloned())
    }

    /// The (cached) view showing `item`.
    pub fn view_for(&mut self, item: &PaneItem, window: &mut Window, cx: &mut Context<Self>) -> AnyView {
        if let Some(v) = self.views.get(item) {
            return v.clone();
        }
        let store = self.store.clone();
        let ws = cx.entity().downgrade();
        let v: AnyView = match item {
            PaneItem::Chat(_) | PaneItem::Channel { .. } => {
                let item = item.clone();
                cx.new(|cx| ChatView::new(item, store, ws, window, cx)).into()
            }
            PaneItem::Activity => cx.new(|cx| ActivityView::new(store, ws, window, cx)).into(),
            PaneItem::Calendar => cx.new(|cx| CalendarView::new(store, ws, window, cx)).into(),
            PaneItem::Settings => cx.new(|cx| SettingsView::new(store, window, cx)).into(),
            PaneItem::Meeting(id) => {
                let id = id.clone();
                cx.new(|cx| MeetingView::new(id, store, ws, window, cx)).into()
            }
        };
        self.views.insert(item.clone(), v.clone());
        v
    }

    /// Shows the command palette overlay.
    pub fn show_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            return;
        }
        if self.store.read(cx).data.calendar.is_empty() {
            let (start_ms, end_ms) = crate::ui::palette::today_range();
            self.store.read(cx).send(Cmd::LoadCalendar { start_ms, end_ms });
        }
        let store = self.store.clone();
        let p = cx.new(|cx| Palette::new(store, window, cx));
        cx.subscribe_in(&p, window, |this, _, ev: &PaletteEvent, window, cx| match ev {
            PaletteEvent::Close => this.hide_palette(window, cx),
            PaletteEvent::Run { action, split } => {
                let (action, split) = (action.clone(), *split);
                this.hide_palette(window, cx);
                this.run(action, split, window, cx);
            }
        })
        .detach();
        self.palette = Some(p);
        cx.notify();
    }

    pub fn hide_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.take().is_some() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn run(&mut self, action: PaletteAction, split: bool, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            PaletteAction::Open(item) => self.open(item, split, window, cx),
            PaletteAction::OpenActivity => self.open(PaneItem::Activity, split, window, cx),
            PaletteAction::OpenCalendar => self.open(PaneItem::Calendar, split, window, cx),
            PaletteAction::OpenSettings => self.open(PaneItem::Settings, split, window, cx),
            PaletteAction::SignOut => self.store.read(cx).send(Cmd::SignOut),
            PaletteAction::CloseTab => self.close_active(cx),
            PaletteAction::Split => self.split_current(window, cx),
            PaletteAction::SetStatus(a) => self.store.read(cx).send(Cmd::SetAvailability(a)),
            PaletteAction::Join { event_id, url } => {
                self.store.read(cx).send(Cmd::JoinMeeting { join_url: url });
                self.open(PaneItem::Meeting(event_id), split, window, cx);
            }
            PaletteAction::Search => {
                window.push_notification(Notification::info("Nachrichtensuche folgt."), cx);
            }
        }
    }

    /// Moves the focused pane's current item into a new pane on the right.
    fn split_current(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let p = self.focused;
        if self.panes.len() >= MAX_PANES {
            return;
        }
        let Some(pane) = self.panes.get_mut(p) else { return };
        if pane.tabs.len() < 2 {
            return;
        }
        let item = pane.tabs.remove(pane.active);
        pane.active = pane.active.min(pane.tabs.len() - 1);
        self.panes.push(Pane { tabs: vec![item], active: 0 });
        self.focused = self.panes.len() - 1;
        cx.notify();
    }

    fn focus_pane(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.panes.len() && self.focused != ix {
            self.focused = ix;
            cx.notify();
        }
    }

    /// Previous/next chat, preferring unread ones; replaces the current
    /// chat tab (stepping through chats must not pile up tabs).
    fn step_chat(&mut self, dir: isize, window: &mut Window, cx: &mut Context<Self>) {
        let order = ordered_items(&self.store.read(cx).data, false);
        let n = order.len() as isize;
        if n == 0 {
            return;
        }
        let cur = self.current_item();
        let ix = cur.as_ref().and_then(|c| order.iter().position(|(i, _)| same_target(i, c))).map(|i| i as isize);
        let at = |k: isize| (ix.unwrap_or(if dir > 0 { -1 } else { 0 }) + dir * k).rem_euclid(n) as usize;
        let pick = (1..=n)
            .map(at)
            .find(|&i| order[i].1)
            .or_else(|| (ix.is_some() || n > 0).then(|| at(1)));
        let Some(pick) = pick else { return };
        let item = order[pick].0.clone();
        if self.find(&item).is_some() {
            self.open(item, false, window, cx);
            return;
        }
        let replace = matches!(cur, Some(PaneItem::Chat(_) | PaneItem::Channel { .. }));
        if replace {
            if let Some(pane) = self.panes.get_mut(self.focused) {
                pane.tabs[pane.active] = item.clone();
            }
            self.gc_views();
            self.view_for(&item, window, cx);
            cx.notify();
        } else {
            self.open(item, false, window, cx);
        }
    }

    fn tab_title(&self, item: &PaneItem, d: &Data) -> String {
        match item {
            PaneItem::Chat(id) => d.chat(id).map(|c| c.name.clone()).unwrap_or_else(|| "Chat".into()),
            PaneItem::Channel { channel, .. } => d
                .channel(channel)
                .map(|(t, c)| format!("{} › {}", t.name, c.name))
                .unwrap_or_else(|| "Kanal".into()),
            PaneItem::Activity => "Aktivität".into(),
            PaneItem::Calendar => "Kalender".into(),
            PaneItem::Settings => "Einstellungen".into(),
            PaneItem::Meeting(_) => d.meeting.as_ref().map(|m| m.title.clone()).unwrap_or_else(|| "Meeting".into()),
        }
    }

    // ---- rendering ----

    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let me = &self.store.read(cx).data.me.presence;
        // gpui-component's TitleBar: drag to move, double click to maximize,
        // and (client-side decorations, e.g. GNOME Wayland) the window buttons.
        let content = div()
            .size_full()
            .flex()
            .items_center()
            .gap(px(12.))
            .pr(px(12.))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("OST"));
        // Signed out: only the name (the sign-in screen covers the rest).
        if crate::ui::login::needed(&self.store.read(cx).data.session) {
            return TitleBar::new()
                .h(px(theme::TITLE_BAR_H))
                .pl(px(12.))
                .bg(c::chrome())
                .border_color(c::border())
                .on_close_window(|_, _, cx| cx.quit())
                .child(content);
        }
        let content = content
            .child(
                div()
                    .id("search")
                    .w(px(460.))
                    .flex_shrink(1.)
                    .mx_auto()
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .border_1()
                    .border_color(rgb(0x2A2E36))
                    .rounded(px(6.))
                    .bg(c::surface())
                    .text_color(c::text_muted())
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| this.show_palette(window, cx)))
                    .child(Icon::new(IconName::Search).size(px(14.)))
                    .child(div().flex_1().child("Suchen oder Befehl …"))
                    .child(widgets::kbd("Ctrl K")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_color(c::text_muted())
                    .child(widgets::dot(widgets::presence_color(me.availability), 8.))
                    .child(widgets::presence_label(me.availability)),
            );
        TitleBar::new()
            .h(px(theme::TITLE_BAR_H))
            .pl(px(12.))
            .bg(c::chrome())
            .border_color(c::border())
            .on_close_window(|_, _, cx| cx.quit())
            .child(content)
    }

    fn rail_button(
        id: &'static str,
        short: &'static str,
        on: bool,
        live: bool,
        badge: usize,
    ) -> Stateful<Div> {
        let (bg, fg) = match (live, on) {
            (true, true) => (Some(c::live_bg()), c::live()),
            (true, false) => (None, c::live()),
            (false, true) => (Some(c::hover()), c::accent()),
            (false, false) => (None, c::text_muted()),
        };
        div()
            .id(id)
            .relative()
            .flex_none()
            .size(px(36.))
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .font_family(theme::MONO)
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .when_some(bg, |d, bg| d.bg(bg))
            .when(bg.is_none(), |d| d.hover(|s| s.bg(c::hover())))
            .child(short)
            .when(badge > 0, |d| d.child(widgets::badge(badge).absolute().top(px(2.)).right(px(2.))))
    }

    fn rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cur = self.current_item();
        let d = &self.store.read(cx).data;
        let mode = self.sidebar.read(cx).mode();
        let meeting = d.meeting.as_ref().map(|m| m.id.clone());
        let unread = d.unread_activity();
        div()
            .w(px(theme::RAIL_W))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .py(px(10.))
            .border_r_1()
            .border_color(c::border())
            .bg(c::chrome())
            .child(
                Self::rail_button("rail-activity", "Ak", cur == Some(PaneItem::Activity), false, unread)
                    .on_click(cx.listener(|this, _, window, cx| this.open(PaneItem::Activity, false, window, cx))),
            )
            .child(Self::rail_button("rail-chats", "Ch", mode == SidebarMode::Chats, false, 0).on_click(cx.listener(
                |this, _, _, cx| this.sidebar.update(cx, |s, cx| s.set_mode(SidebarMode::Chats, cx)),
            )))
            .child(Self::rail_button("rail-teams", "Te", mode == SidebarMode::Teams, false, 0).on_click(cx.listener(
                |this, _, _, cx| this.sidebar.update(cx, |s, cx| s.set_mode(SidebarMode::Teams, cx)),
            )))
            .child(
                Self::rail_button("rail-calendar", "Ka", cur == Some(PaneItem::Calendar), false, 0)
                    .on_click(cx.listener(|this, _, window, cx| this.open(PaneItem::Calendar, false, window, cx))),
            )
            .when_some(meeting, |d, id| {
                let on = cur == Some(PaneItem::Meeting(id.clone()));
                d.child(
                    Self::rail_button("rail-meeting", "Mt", on, true, 0)
                        .on_click(cx.listener(move |this, _, window, cx| this.open(PaneItem::Meeting(id.clone()), false, window, cx))),
                )
            })
            .child(div().flex_1())
            .child(
                Self::rail_button("rail-settings", "Ei", cur == Some(PaneItem::Settings), false, 0)
                    .on_click(cx.listener(|this, _, window, cx| this.open(PaneItem::Settings, false, window, cx))),
            )
    }

    fn tab_bar(&self, p: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let pane = &self.panes[p];
        let focused = p == self.focused;
        let d = &self.store.read(cx).data;
        let tabs: Vec<_> = pane
            .tabs
            .iter()
            .enumerate()
            .map(|(t, item)| {
                let active = t == pane.active;
                // A running meeting's tab stays recognisable: live colour and dot.
                let live = matches!(item, PaneItem::Meeting(id) if d.meeting.as_ref().is_some_and(|m| &m.id == id));
                let top = if !active {
                    gpui_kit::transparent_black()
                } else if live {
                    c::live()
                } else if focused {
                    c::accent()
                } else {
                    rgb(0x3A3F49).into()
                };
                div()
                    .id(("tab", p * 100 + t))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(12.))
                    .border_t_2()
                    .border_color(top)
                    .cursor_pointer()
                    .when(active, |d| d.bg(c::bg()).text_color(c::text()))
                    .when(!active, |d| d.text_color(c::text_faint()).hover(|s| s.text_color(c::text())))
                    .when(live, |d| d.bg(c::live_bg()).text_color(c::live()).child(widgets::dot(c::live(), 7.)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(pane) = this.panes.get_mut(p) {
                            pane.active = t;
                        }
                        this.focused = p;
                        cx.notify();
                    }))
                    .child(self.tab_title(item, d))
                    .child(
                        div()
                            .id(("tab-close", p * 100 + t))
                            .text_color(c::text_faint())
                            .hover(|s| s.text_color(c::text()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.close_tab(p, t, cx);
                            }))
                            .child("×"),
                    )
            })
            .collect();
        div()
            .h(px(theme::TAB_BAR_H))
            .flex_none()
            .flex()
            .items_stretch()
            .border_b_1()
            .border_color(c::border())
            .bg(c::chrome())
            .text_size(px(theme::TEXT_SM))
            .children(tabs)
            .child(
                div()
                    .id(("tab-new", p))
                    .flex()
                    .items_center()
                    .px(px(12.))
                    .text_color(c::text_faint())
                    .cursor_pointer()
                    .hover(|s| s.text_color(c::text()))
                    .on_click(cx.listener(|this, _, window, cx| this.show_palette(window, cx)))
                    .child("+"),
            )
    }

    fn empty_hint() -> Div {
        let line = |k: &'static str, t: &'static str| {
            div().flex().items_center().gap(px(10.)).child(div().w(px(70.)).flex().justify_end().child(widgets::kbd(k))).child(t)
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .text_size(px(theme::TEXT_SM))
            .text_color(c::text_faint())
            .child(line("Ctrl K", "Suchen oder Befehl"))
            .child(line("Ctrl \\", "Split öffnen"))
            .child(line("Alt ↑↓", "Chat wechseln"))
    }

    fn pane(&mut self, p: usize, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let item = self.panes[p].current().cloned();
        let view = item.as_ref().map(|i| self.view_for(i, window, cx));
        let focused = p == self.focused;
        let last = p + 1 == self.panes.len();
        let dock = if focused {
            let shown = self.panes.iter().any(|pn| pn.tabs.iter().any(|t| matches!(t, PaneItem::Meeting(_))));
            if shown { None } else { crate::ui::meeting::docked(&self.store, cx.weak_entity(), cx) }
        } else {
            None
        };
        div()
            .id(("pane", p))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .when(!last, |d| d.border_r_1().border_color(c::border()))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| this.focus_pane(p, cx)))
            .child(self.tab_bar(p, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .overflow_hidden()
                    .child(match view {
                        Some(v) => div().size_full().child(v).into_any_element(),
                        None => Self::empty_hint().into_any_element(),
                    }),
            )
            .children(dock)
    }

    fn status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.store.read(cx).data;
        let (color, text) = match d.conn {
            ConnState::Connected => (c::ok(), "Push verbunden"),
            ConnState::Connecting => (rgb(0xE8C76B).into(), "Verbinde …"),
            ConnState::Offline => (c::danger(), "Offline"),
        };
        div()
            .h(px(theme::STATUS_BAR_H))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(16.))
            .px(px(12.))
            .border_t_1()
            .border_color(c::border())
            .bg(c::chrome())
            .text_size(px(theme::TEXT_XS))
            .text_color(c::text_faint())
            .child(div().flex().items_center().gap(px(6.)).child(widgets::dot(color, 6.)).child(text))
            .child("Ctrl \\ Split")
            .child("Ctrl 1–3 Pane")
            .child("Alt ↑↓ Chat wechseln")
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .when_some(d.last_error.clone(), |r, e| {
                        r.child(div().max_w(px(520.)).truncate().text_color(c::danger()).child(e))
                    })
                    .when_some(self.ram_mb, |r, mb| r.child(format!("RAM {mb} MB"))),
            )
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.current_item();
        self.sidebar.update(cx, |s, cx| s.set_selected(current, cx));
        let panes: Vec<_> = (0..self.panes.len()).map(|p| self.pane(p, window, cx).into_any_element()).collect();
        let palette = self.palette.clone();
        let show_login = crate::ui::login::needed(&self.store.read(cx).data.session);

        crate::theme::with_fallbacks(div())
            .id("workspace")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(c::bg())
            .text_color(c::text())
            .text_size(px(theme::TEXT))
            .on_action(cx.listener(|this, _: &OpenPalette, window, cx| this.show_palette(window, cx)))
            .on_action(cx.listener(|this, _: &ClosePalette, window, cx| this.hide_palette(window, cx)))
            .on_action(cx.listener(|this, _: &SplitCurrent, window, cx| this.split_current(window, cx)))
            .on_action(cx.listener(|this, _: &CloseTab, _, cx| this.close_active(cx)))
            .on_action(cx.listener(|this, _: &FocusPane1, _, cx| this.focus_pane(0, cx)))
            .on_action(cx.listener(|this, _: &FocusPane2, _, cx| this.focus_pane(1, cx)))
            .on_action(cx.listener(|this, _: &FocusPane3, _, cx| this.focus_pane(2, cx)))
            .on_action(cx.listener(|this, _: &PrevChat, window, cx| this.step_chat(-1, window, cx)))
            .on_action(cx.listener(|this, _: &NextChat, window, cx| this.step_chat(1, window, cx)))
            .on_action(cx.listener(|this, _: &OpenActivity, window, cx| this.open(PaneItem::Activity, false, window, cx)))
            .on_action(cx.listener(|this, _: &OpenCalendar, window, cx| this.open(PaneItem::Calendar, false, window, cx)))
            .child(self.title_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.rail(cx))
                    .child(self.sidebar.clone())
                    .child(div().flex_1().min_w_0().h_full().flex().children(panes)),
            )
            .child(self.status_bar(cx))
            .when(show_login, |d| d.child(self.login.clone()))
            .when(!show_login, |d| d.children(crate::ui::call::incoming_card(&self.store, cx)))
            .children(palette.filter(|_| !show_login).map(|p| {
                div()
                    .id("palette-backdrop")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .justify_center()
                    .items_start()
                    .pt(px(90.))
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.hide_palette(window, cx)))
                    .child(p)
            }))
    }
}
