//! The root view: title bar, rail, sidebar, split panes with tabs,
//! status bar, palette overlay. Owns the pane layout and creates the
//! per-item views.
//!
//! TODO(shell agent): the full design (title bar search button, rail
//! with badges, tab bar, split handling, status bar, palette overlay,
//! keyboard actions). The public API below is what other views call;
//! keep it stable.

use std::collections::HashMap;

use gpui_kit::*;

use crate::model::PaneItem;
use crate::store::Store;
use crate::ui::{activity::ActivityView, calendar::CalendarView, chat::ChatView, meeting::MeetingView};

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
}

impl Workspace {
    pub fn new(store: Entity<Store>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        Self { store, panes: vec![Pane { tabs: vec![], active: 0 }], focused: 0, views: HashMap::new() }
    }

    /// Opens `item`: focuses its tab if a pane has it, else adds a tab to
    /// the focused pane (or, with `split`, to a new pane on the right).
    pub fn open(&mut self, item: PaneItem, split: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((p, t)) = self.find(&item) {
            self.focused = p;
            self.panes[p].active = t;
        } else {
            if split && self.panes.len() < 3 {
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
        let pane = &mut self.panes[self.focused];
        if pane.tabs.is_empty() {
            return;
        }
        pane.tabs.remove(pane.active);
        pane.active = pane.active.min(pane.tabs.len().saturating_sub(1));
        if pane.tabs.is_empty() && self.panes.len() > 1 {
            self.panes.remove(self.focused);
            self.focused = self.focused.min(self.panes.len() - 1);
        }
        cx.notify();
    }

    fn find(&self, item: &PaneItem) -> Option<(usize, usize)> {
        self.panes
            .iter()
            .enumerate()
            .find_map(|(p, pane)| pane.tabs.iter().position(|t| t == item).map(|t| (p, t)))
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
            PaneItem::Meeting(id) => {
                let id = id.clone();
                cx.new(|cx| MeetingView::new(id, store, ws, window, cx)).into()
            }
        };
        self.views.insert(item.clone(), v.clone());
        v
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items: Vec<Option<PaneItem>> = self.panes.iter().map(|p| p.current().cloned()).collect();
        let views: Vec<Option<AnyView>> =
            items.iter().map(|i| i.as_ref().map(|i| self.view_for(i, window, cx))).collect();
        div()
            .size_full()
            .flex()
            .bg(crate::theme::c::bg())
            .text_color(crate::theme::c::text())
            .children(views.into_iter().map(|v| div().flex_1().h_full().children(v)))
    }
}

impl Workspace {
    /// Shows the command palette overlay. TODO(shell agent).
    pub fn show_palette(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
    }
}

/// Global keybindings. TODO(shell agent): actions + bindings.
pub fn bind_keys(_cx: &mut App) {}
