//! Activity feed pane: filter pills, a virtualized list of rows, keyboard
//! navigation (up/down, j/k, Enter, Ctrl+Enter = split, Shift+Esc = all read).

use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::*;

use crate::engine::Cmd;
use crate::model::{ActivityItem, ActivityKind};
use crate::store::Store;
use crate::theme::{self, c};
use crate::ui::widgets;
use crate::ui::workspace::Workspace;

const ROW_H: f32 = 68.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Mentions,
    Replies,
    Reactions,
    Calls,
}

impl Filter {
    const ALL: [Filter; 5] = [Filter::All, Filter::Mentions, Filter::Replies, Filter::Reactions, Filter::Calls];

    fn label(self) -> &'static str {
        match self {
            Filter::All => "Alle",
            Filter::Mentions => "@ Erwähnungen",
            Filter::Replies => "Antworten",
            Filter::Reactions => "Reaktionen",
            Filter::Calls => "Anrufe",
        }
    }

    fn matches(self, k: ActivityKind) -> bool {
        match self {
            Filter::All => true,
            Filter::Mentions => k == ActivityKind::Mention,
            Filter::Replies => k == ActivityKind::Reply,
            Filter::Reactions => k == ActivityKind::Reaction,
            Filter::Calls => k == ActivityKind::MissedCall,
        }
    }
}

pub struct ActivityView {
    store: Entity<Store>,
    ws: WeakEntity<Workspace>,
    focus: FocusHandle,
    list: UniformListScrollHandle,
    filter: Filter,
    selected: usize,
}

impl ActivityView {
    pub fn new(store: Entity<Store>, ws: WeakEntity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        // Always refresh: the feed changes while the pane is closed.
        store.read(cx).send(Cmd::LoadActivity);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self { store, ws, focus, list: UniformListScrollHandle::new(), filter: Filter::All, selected: 0 }
    }

    /// The items passing the current filter (cloned: small, and rows are rendered lazily).
    fn visible(&self, cx: &App) -> Vec<ActivityItem> {
        self.store.read(cx).data.activity.iter().filter(|a| self.filter.matches(a.kind)).cloned().collect()
    }

    fn mark_read(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            s.send(Cmd::MarkActivityRead { id: id.clone() });
            for a in s.data.activity.iter_mut() {
                if id.as_ref().is_none_or(|i| *i == a.id) {
                    a.unread = false;
                }
            }
            cx.notify();
        });
    }

    fn activate(&mut self, ix: usize, split: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.visible(cx).into_iter().nth(ix) else { return };
        self.selected = ix;
        if item.unread {
            self.mark_read(Some(item.id.clone()), cx);
        }
        if let Some(target) = item.target {
            self.ws.update(cx, |w, cx| w.open(target, split, window, cx)).ok();
        }
        cx.notify();
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.visible(cx).len();
        if n == 0 {
            return;
        }
        self.selected = self.selected.saturating_add_signed(delta).min(n - 1);
        self.list.scroll_to_item(self.selected, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn set_filter(&mut self, f: Filter, cx: &mut Context<Self>) {
        self.filter = f;
        self.selected = 0;
        cx.notify();
    }

    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let ctrl = k.modifiers.control;
        match k.key.as_str() {
            "escape" if k.modifiers.shift => self.mark_read(None, cx),
            "down" | "j" if !ctrl => self.move_selection(1, cx),
            "up" | "k" if !ctrl => self.move_selection(-1, cx),
            "enter" => self.activate(self.selected, ctrl, window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn row(&self, ix: usize, a: &ActivityItem, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let selected = ix == self.selected;
        let mut row = div()
            .id(("act", ix))
            .relative()
            .w_full()
            .h(px(ROW_H))
            .flex_none()
            .flex()
            .gap(px(10.))
            .px(px(14.))
            .py(px(8.))
            .border_t_1()
            .border_color(c::border_soft())
            .cursor_pointer()
            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                this.activate(ix, ev.modifiers().control, window, cx);
            }));
        row = if selected { row.bg(c::selected()) } else { row.hover(|s| s.bg(c::hover())) };
        if selected {
            row = row.child(div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(c::accent()));
        }
        row.child(widgets::avatar(&a.actor, 26., false))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap(px(6.))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .line_height(px(18.))
                                    .font_weight(if a.unread { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                    .child(a.title.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(c::text_faint())
                                    .child(widgets::short_time(a.time_ms)),
                            ),
                    )
                    .child(
                        div()
                            .h(px(17.))
                            .truncate()
                            .line_height(px(17.))
                            .text_size(px(theme::TEXT_SM))
                            .text_color(c::text_muted())
                            .child(a.preview.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .line_height(px(15.))
                            .text_size(px(theme::TEXT_XS))
                            .text_color(c::text_faint())
                            .child(a.context.clone()),
                    ),
            )
    }
}

impl Render for ActivityView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let unread = self.store.read(cx).data.unread_activity();
        let n = self.visible(cx).len();
        if n > 0 && self.selected >= n {
            self.selected = n - 1;
        }

        let header = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(14.))
            .pt(px(12.))
            .pb(px(8.))
            .child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(14.)).child("Aktivität"))
            .children((unread > 0).then(|| widgets::badge(unread)))
            .child(
                div()
                    .id("all-read")
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(theme::TEXT_XS))
                    .text_color(c::text_muted())
                    .cursor_pointer()
                    .hover(|s| s.text_color(c::text()))
                    .on_click(cx.listener(|this, _, _, cx| this.mark_read(None, cx)))
                    .child("Alle gelesen")
                    .child(widgets::kbd("Shift Esc")),
            );

        let pills = div().flex_none().flex().gap(px(4.)).px(px(14.)).pb(px(8.)).children(
            Filter::ALL.iter().enumerate().map(|(i, f)| {
                let f = *f;
                widgets::pill(("act-filter", i), f.label(), self.filter == f)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_filter(f, cx)))
            }),
        );

        let body = if n == 0 {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(c::text_faint())
                .child(if self.filter == Filter::All { "Keine Aktivität" } else { "Keine Einträge in diesem Filter" })
                .into_any_element()
        } else {
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    uniform_list(
                        "activity-list",
                        n,
                        cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                            let items = this.visible(cx);
                            range
                                .filter_map(|ix| items.get(ix).map(|a| (ix, a.clone())))
                                .map(|(ix, a)| this.row(ix, &a, cx))
                                .collect::<Vec<_>>()
                        }),
                    )
                    .track_scroll(&self.list)
                    .size_full(),
                )
                .child(Scrollbar::vertical(&self.list).mode(ScrollbarMode::Always))
                .into_any_element()
        };

        div()
            .id("activity-view")
            .key_context("Activity")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.on_key(ev, window, cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| window.focus(&this.focus, cx)))
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(c::chrome())
            .child(header)
            .child(pills)
            .child(body)
    }
}
