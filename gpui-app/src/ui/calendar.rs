//! Calendar pane: work week (default), day and agenda views, a detail
//! panel with RSVP/join for the selected event.
//!
//! Keys: t = today, left/right = previous/next range, Esc = close details.

use std::time::Duration;

use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder as _;
use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};

use crate::engine::Cmd;
use crate::model::{CalendarEvent, PaneItem, Rsvp, ShowAs};
use crate::store::Store;
use crate::theme::{self, c};
use crate::ui::widgets;
use crate::ui::workspace::Workspace;

const HOUR_H: f32 = 60.;
const TIME_COL_W: f32 = 44.;
const HEAD_H: f32 = 32.;
const WEEKDAYS: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
const WEEKDAYS_LONG: [&str; 7] = ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"];
const MONTHS: [&str; 12] = [
    "Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Day,
    Week,
    Agenda,
}

fn today() -> Date {
    Timestamp::now().to_zoned_datetime(TimeZone::system()).date()
}

fn week_start(d: Date) -> Date {
    d.checked_sub((d.weekday().to_monday_zero_offset() as i64).days()).unwrap_or(d)
}

fn add_days(d: Date, n: i64) -> Date {
    d.checked_add(n.days()).unwrap_or(d)
}

fn day_start_ms(d: Date) -> i64 {
    d.at(0, 0, 0, 0).to_zoned_datetime(TimeZone::system()).map(|z| z.timestamp().as_millisecond()).unwrap_or(0)
}

/// (date, minutes since local midnight) of a timestamp.
fn local(ms: i64) -> Option<(Date, i32)> {
    let z = Timestamp::from_millisecond(ms).ok()?.to_zoned_datetime(TimeZone::system());
    Some((z.date(), z.hour() as i32 * 60 + z.minute() as i32))
}

fn hm(min: i32) -> String {
    format!("{:02}:{:02}", min / 60, min % 60)
}

fn weekday_ix(d: Date) -> usize {
    d.weekday().to_monday_zero_offset() as usize
}

fn day_label(d: Date) -> String {
    format!("{} {}.{}.", WEEKDAYS[weekday_ix(d)], d.day(), d.month())
}

fn range_text(mode: Mode, a: Date, b: Date) -> String {
    let m = |d: Date| MONTHS[(d.month() as usize).saturating_sub(1).min(11)];
    match mode {
        Mode::Day => format!("{}, {}. {} {}", WEEKDAYS_LONG[weekday_ix(a)], a.day(), m(a), a.year()),
        _ if a.month() == b.month() && a.year() == b.year() => format!("{}.–{}. {} {}", a.day(), b.day(), m(a), a.year()),
        _ if a.year() == b.year() => format!("{}. {} – {}. {} {}", a.day(), m(a), b.day(), m(b), a.year()),
        _ => format!("{}. {} {} – {}. {} {}", a.day(), m(a), a.year(), b.day(), m(b), b.year()),
    }
}

pub struct CalendarView {
    store: Entity<Store>,
    ws: WeakEntity<Workspace>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    mode: Mode,
    anchor: Date,
    selected: Option<String>,
}

impl CalendarView {
    pub fn new(store: Entity<Store>, ws: WeakEntity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        // The current-time line moves: re-render once a minute.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(60)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let scroll = ScrollHandle::new();
        scroll.set_offset(point(px(0.), px(-8. * HOUR_H)));
        let view = Self { store, ws, focus, scroll, mode: Mode::Week, anchor: today(), selected: None };
        view.load(cx);
        view
    }

    /// First day (inclusive) and last day (inclusive) of the visible range.
    fn range(&self) -> (Date, Date) {
        match self.mode {
            Mode::Day => (self.anchor, self.anchor),
            Mode::Week => {
                let s = week_start(self.anchor);
                (s, add_days(s, 4))
            }
            Mode::Agenda => {
                let s = week_start(self.anchor);
                (s, add_days(s, 6))
            }
        }
    }

    fn load(&self, cx: &App) {
        let (a, b) = self.range();
        self.store.read(cx).send(Cmd::LoadCalendar { start_ms: day_start_ms(a), end_ms: day_start_ms(add_days(b, 1)) });
    }

    fn navigate(&mut self, dir: i64, cx: &mut Context<Self>) {
        self.anchor = add_days(self.anchor, if self.mode == Mode::Day { dir } else { 7 * dir });
        self.selected = None;
        self.load(cx);
        cx.notify();
    }

    fn go_today(&mut self, cx: &mut Context<Self>) {
        self.anchor = today();
        self.selected = None;
        self.load(cx);
        cx.notify();
    }

    fn set_mode(&mut self, m: Mode, cx: &mut Context<Self>) {
        self.mode = m;
        self.load(cx);
        cx.notify();
    }

    fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
            return;
        }
        match k.key.as_str() {
            "t" => self.go_today(cx),
            "left" => self.navigate(-1, cx),
            "right" => self.navigate(1, cx),
            "escape" if self.selected.is_some() => {
                self.selected = None;
                cx.notify();
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn event(&self, id: &str, cx: &App) -> Option<CalendarEvent> {
        self.store.read(cx).data.calendar.iter().find(|e| e.id == id).cloned()
    }

    fn join(&mut self, ev: &CalendarEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(url) = ev.join_url.clone() else { return };
        self.store.read(cx).send(Cmd::JoinMeeting { join_url: url });
        let id = ev.id.clone();
        self.ws.update(cx, |w, cx| w.open(PaneItem::Meeting(id), false, window, cx)).ok();
    }

    fn rsvp(&mut self, id: &str, rsvp: Rsvp, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            s.send(Cmd::Rsvp { event_id: id.to_string(), rsvp });
            if let Some(e) = s.data.calendar.iter_mut().find(|e| e.id == id) {
                e.rsvp = rsvp;
            }
            cx.notify();
        });
    }

    // ---- rendering --------------------------------------------------------

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (a, b) = self.range();
        let nav = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .px(px(8.))
                .py(px(2.))
                .rounded(px(4.))
                .text_color(c::text_muted())
                .cursor_pointer()
                .hover(|s| s.bg(c::hover()).text_color(c::text()))
                .child(label)
        };
        let modes = [(Mode::Day, "Tag"), (Mode::Week, "Arbeitswoche"), (Mode::Agenda, "Agenda")];
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(16.))
            .py(px(10.))
            .border_b_1()
            .border_color(c::border())
            .child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(14.)).child("Kalender"))
            .child(div().text_color(c::text_muted()).child(range_text(self.mode, a, b)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .text_size(px(theme::TEXT_SM))
                    .child(nav("cal-prev", "‹").on_click(cx.listener(|this, _, _, cx| this.navigate(-1, cx))))
                    .child(nav("cal-today", "Heute").on_click(cx.listener(|this, _, _, cx| this.go_today(cx))))
                    .child(nav("cal-next", "›").on_click(cx.listener(|this, _, _, cx| this.navigate(1, cx)))),
            )
            .child(
                div().ml_auto().flex().gap(px(4.)).text_size(px(theme::TEXT_SM)).children(modes.map(|(m, label)| {
                    widgets::pill(("cal-mode", m as usize), label, self.mode == m)
                        .on_click(cx.listener(move |this, _, _, cx| this.set_mode(m, cx)))
                })),
            )
    }

    /// Events (not all-day, not cancelled-hidden) starting on `d`.
    fn timed_on(events: &[CalendarEvent], d: Date) -> Vec<&CalendarEvent> {
        let mut v: Vec<&CalendarEvent> =
            events.iter().filter(|e| !e.all_day && local(e.start_ms).is_some_and(|(ed, _)| ed == d)).collect();
        v.sort_by_key(|e| (e.start_ms, e.end_ms));
        v
    }

    fn event_box(&self, e: &CalendarEvent, col: usize, cols: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (_, start) = local(e.start_ms).unwrap_or((today(), 0));
        let dur = (((e.end_ms - e.start_ms) / 60_000) as i32).clamp(15, 24 * 60 - start);
        let h = (dur as f32 * HOUR_H / 60. - 3.).max(16.);
        let tentative = !e.live && (e.rsvp == Rsvp::None || e.rsvp == Rsvp::Tentative || e.show_as == ShowAs::Tentative);
        let id = e.id.clone();
        let selected = self.selected.as_deref() == Some(e.id.as_str());

        let mut b = div()
            .id(SharedString::from(format!("ev-{}", e.id)))
            .size_full()
            .overflow_hidden()
            .px(px(6.))
            .py(px(3.))
            .rounded(px(5.))
            .text_size(px(theme::TEXT_SM))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected = Some(id.clone());
                cx.notify();
            }));
        b = if e.live {
            b.bg(c::live_bg()).border_1().border_color(c::live())
        } else if tentative {
            // Dashed outline like the mock; text is lighter as a fallback cue.
            b.border_1().border_dashed().border_color(rgb(0x4A5060)).text_color(c::text_muted())
        } else {
            b.bg(rgb(0x1A2033)).border_l(px(3.)).border_color(c::accent())
        };
        if selected {
            b = b.bg(c::selected()).border_color(c::accent());
        }
        if e.cancelled {
            b = b.text_color(c::text_faint()).line_through();
        }

        let meta: AnyElement = if e.live {
            div()
                .flex()
                .gap(px(4.))
                .text_size(px(theme::TEXT_XS))
                .text_color(c::live())
                .child("läuft ·")
                .child({
                    let ev = e.clone();
                    div()
                        .id(SharedString::from(format!("join-{}", e.id)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .underline()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.join(&ev, window, cx);
                        }))
                        .child("Beitreten")
                })
                .into_any_element()
        } else {
            let text = if e.rsvp == Rsvp::None && tentative {
                "Zusage offen".to_string()
            } else {
                e.location.clone().unwrap_or_default()
            };
            div().truncate().text_size(px(theme::TEXT_XS)).text_color(rgb(0xC9CDD4)).child(text).into_any_element()
        };
        let b = b.child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(e.subject.clone())).child(meta);

        div()
            .absolute()
            .top(px(start as f32 * HOUR_H / 60.))
            .h(px(h))
            .left(relative(col as f32 / cols as f32))
            .w(relative(1. / cols as f32))
            .px(px(3.))
            .child(b)
    }

    /// Greedy column assignment for overlapping events: (event, column, columns in its cluster).
    fn layout(evs: &[&CalendarEvent]) -> Vec<(usize, usize, usize)> {
        let mut out: Vec<(usize, usize, usize)> = Vec::new();
        let mut cluster: Vec<usize> = Vec::new();
        let mut col_ends: Vec<i64> = Vec::new();
        let mut cluster_end = i64::MIN;
        let flush = |cluster: &mut Vec<usize>, col_ends: &mut Vec<i64>, out: &mut Vec<(usize, usize, usize)>| {
            let n = col_ends.len().max(1);
            for o in out.iter_mut().filter(|o| cluster.contains(&o.0)) {
                o.2 = n;
            }
            cluster.clear();
            col_ends.clear();
        };
        for (i, e) in evs.iter().enumerate() {
            let end = e.end_ms.max(e.start_ms + 15 * 60_000);
            if e.start_ms >= cluster_end {
                flush(&mut cluster, &mut col_ends, &mut out);
            }
            let col = match col_ends.iter().position(|&ce| ce <= e.start_ms) {
                Some(c) => {
                    col_ends[c] = end;
                    c
                }
                None => {
                    col_ends.push(end);
                    col_ends.len() - 1
                }
            };
            cluster_end = if cluster.is_empty() { end } else { cluster_end.max(end) };
            cluster.push(i);
            out.push((i, col, 1));
        }
        flush(&mut cluster, &mut col_ends, &mut out);
        out
    }

    fn grid(&self, days: &[Date], events: &[CalendarEvent], cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = today();
        let now_min = Timestamp::now().to_zoned_datetime(TimeZone::system());
        let now_min = now_min.hour() as f32 * 60. + now_min.minute() as f32;

        // Day headers (fixed above the scrolling grid).
        let heads = days.iter().map(|&d| {
            let is_today = d == t;
            div()
                .flex_1()
                .min_w_0()
                .h(px(HEAD_H))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .border_l_1()
                .border_b_1()
                .border_color(c::border_soft())
                .text_size(px(theme::TEXT_SM))
                .text_color(if is_today { c::accent() } else { c::text_muted() })
                .when(is_today, |s| s.bg(rgb(0x11141A)))
                .child(if is_today {
                    format!("{} {} · heute", WEEKDAYS[weekday_ix(d)], d.day())
                } else {
                    format!("{} {}", WEEKDAYS[weekday_ix(d)], d.day())
                })
        });
        let header = div()
            .flex_none()
            .flex()
            .border_b_1()
            .border_color(c::border())
            .child(div().flex_none().w(px(TIME_COL_W)))
            .children(heads);

        // All-day strip.
        let all_day: Vec<Vec<&CalendarEvent>> = days
            .iter()
            .map(|&d| events.iter().filter(|e| e.all_day && local(e.start_ms).is_some_and(|(ed, _)| ed == d)).collect())
            .collect();
        let strip = all_day.iter().any(|v| !v.is_empty()).then(|| {
            div()
                .flex_none()
                .flex()
                .border_b_1()
                .border_color(c::border())
                .child(div().flex_none().w(px(TIME_COL_W)))
                .children(all_day.iter().map(|v| {
                    div().flex_1().min_w_0().flex().flex_col().gap(px(2.)).p(px(3.)).border_l_1().border_color(c::border_soft()).children(
                        v.iter().map(|e| {
                            let id = e.id.clone();
                            div()
                                .id(SharedString::from(format!("allday-{}", e.id)))
                                .truncate()
                                .px(px(6.))
                                .rounded(px(4.))
                                .bg(rgb(0x1A2033))
                                .text_size(px(theme::TEXT_XS))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected = Some(id.clone());
                                    cx.notify();
                                }))
                                .child(e.subject.clone())
                        }),
                    )
                }))
        });

        let hours = div().flex_none().w(px(TIME_COL_W)).children((0..24).map(|h| {
            div()
                .h(px(HOUR_H))
                .pr(px(6.))
                .text_right()
                .text_size(px(theme::TEXT_XS))
                .text_color(c::text_faint())
                .child(if h == 0 { String::new() } else { h.to_string() })
        }));

        let cols = days.iter().enumerate().map(|(i, &d)| {
            let evs = Self::timed_on(events, d);
            let placed = Self::layout(&evs);
            let is_today = d == t;
            div()
                .id(("cal-day", i))
                .relative()
                .flex_1()
                .min_w_0()
                .h(px(24. * HOUR_H))
                .border_l_1()
                .border_color(c::border_soft())
                .when(is_today, |s| s.bg(rgb(0x11141A)))
                .children(placed.into_iter().map(|(ix, col, n)| self.event_box(evs[ix], col, n, cx)))
                .when(is_today, |s| {
                    s.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(now_min * HOUR_H / 60.))
                            .h(px(1.))
                            .bg(c::danger())
                            .child(div().absolute().left(px(-3.)).top(px(-3.)).size(px(7.)).rounded_full().bg(c::danger())),
                    )
                })
        });

        // Hour lines behind the columns.
        let lines = (0..24).map(|h| {
            div().absolute().left(px(TIME_COL_W)).right_0().top(px(h as f32 * HOUR_H)).h(px(1.)).bg(c::border_soft())
        });

        let body = div().relative().flex_1().min_h_0().child(
            div()
                .id("cal-scroll")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(div().relative().flex().children(lines).child(hours).children(cols)),
        )
        .child(Scrollbar::vertical(&self.scroll).mode(ScrollbarMode::Always));

        div().flex_1().min_h_0().flex().flex_col().child(header).children(strip).child(body)
    }

    fn agenda(&self, days: &[Date], events: &[CalendarEvent], cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = today();
        let mut groups: Vec<AnyElement> = Vec::new();
        for &d in days {
            let mut evs: Vec<&CalendarEvent> =
                events.iter().filter(|e| local(e.start_ms).is_some_and(|(ed, _)| ed == d)).collect();
            if evs.is_empty() {
                continue;
            }
            evs.sort_by_key(|e| (!e.all_day, e.start_ms));
            let head = format!(
                "{}, {}. {}{}",
                WEEKDAYS_LONG[weekday_ix(d)],
                d.day(),
                MONTHS[(d.month() as usize).saturating_sub(1).min(11)],
                if d == t { " · heute" } else { "" }
            );
            let rows = evs.into_iter().map(|e| {
                let id = e.id.clone();
                let ev = e.clone();
                let time = if e.all_day {
                    "ganztägig".to_string()
                } else {
                    let s = local(e.start_ms).map(|x| x.1).unwrap_or(0);
                    let en = local(e.end_ms).map(|x| x.1).unwrap_or(s);
                    format!("{}–{}", hm(s), hm(en))
                };
                div()
                    .id(SharedString::from(format!("ag-{}", e.id)))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .px(px(16.))
                    .py(px(7.))
                    .border_t_1()
                    .border_color(c::border_soft())
                    .cursor_pointer()
                    .hover(|s| s.bg(c::hover()))
                    .when(self.selected.as_deref() == Some(e.id.as_str()), |s| s.bg(c::selected()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = Some(id.clone());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_none()
                            .w(px(96.))
                            .font_family(theme::MONO)
                            .text_size(px(theme::TEXT_SM))
                            .text_color(c::text_muted())
                            .child(time),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(e.cancelled, |s| s.line_through().text_color(c::text_faint()))
                            .child(e.subject.clone()),
                    )
                    .child(
                        div()
                            .w(px(160.))
                            .flex_none()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(c::text_faint())
                            .child(e.location.clone().unwrap_or_default()),
                    )
                    .child(div().flex_none().w(px(84.)).flex().justify_end().children(ev.join_url.is_some().then(|| {
                        let j = ev.clone();
                        let (fg, bd) = if ev.live { (c::live(), c::live()) } else { (c::text_muted(), rgb(0x2A2E36).into()) };
                        widgets::ghost_button(SharedString::from(format!("ag-join-{}", ev.id)), "Beitreten")
                            .text_size(px(theme::TEXT_XS))
                            .text_color(fg)
                            .border_color(bd)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.join(&j, window, cx);
                            }))
                    })))
            });
            groups.push(
                div()
                    .child(
                        div()
                            .px(px(16.))
                            .pt(px(12.))
                            .pb(px(6.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if d == t { c::accent() } else { c::text_muted() })
                            .child(head),
                    )
                    .children(rows)
                    .into_any_element(),
            );
        }
        if groups.is_empty() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(c::text_faint())
                .child("Keine Termine in diesem Zeitraum")
                .into_any_element();
        }
        div().id("cal-agenda").flex_1().min_h_0().overflow_y_scroll().children(groups).into_any_element()
    }

    fn details(&self, e: &CalendarEvent, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let time = match (local(e.start_ms), local(e.end_ms)) {
            _ if e.all_day => local(e.start_ms).map(|(d, _)| format!("{} · ganztägig", day_label(d))).unwrap_or_default(),
            (Some((d, s)), Some((_, en))) => format!("{} · {}–{}", day_label(d), hm(s), hm(en)),
            _ => String::new(),
        };
        let row = |label: &'static str, value: String| {
            div()
                .flex()
                .gap(px(8.))
                .text_size(px(theme::TEXT_SM))
                .child(div().flex_none().w(px(76.)).text_color(c::text_faint()).child(label))
                .child(div().flex_1().min_w_0().child(value))
        };
        let rsvp_btn = |ix: usize, label: &'static str, r: Rsvp| {
            let id = e.id.clone();
            let on = e.rsvp == r;
            widgets::ghost_button(("rsvp", ix), label)
                .text_size(px(theme::TEXT_SM))
                .when(on, |s| s.bg(c::hover()).border_color(c::accent()).text_color(c::accent()))
                .on_click(cx.listener(move |this, _, _, cx| this.rsvp(&id, r, cx)))
        };
        let ev = e.clone();
        div()
            .id("cal-details")
            .occlude()
            .absolute()
            .top(px(52.))
            .right(px(16.))
            .w(px(340.))
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(c::border_strong())
            .bg(c::surface())
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().font_weight(FontWeight::SEMIBOLD).text_size(px(14.)).child(e.subject.clone()))
                    .child(
                        div()
                            .id("cal-details-close")
                            .flex_none()
                            .px(px(6.))
                            .rounded(px(4.))
                            .text_color(c::text_muted())
                            .cursor_pointer()
                            .hover(|s| s.bg(c::hover()))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.selected = None;
                                cx.notify();
                            }))
                            .child("×"),
                    ),
            )
            .child(row("Zeit", time))
            .child(row("Organisator", e.organizer.clone()))
            .children(e.location.clone().map(|l| row("Ort", l)))
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .pt(px(4.))
                    .child(rsvp_btn(0, "Zusagen", Rsvp::Accepted))
                    .child(rsvp_btn(1, "Vorläufig", Rsvp::Tentative))
                    .child(rsvp_btn(2, "Absagen", Rsvp::Declined)),
            )
            .children(e.join_url.is_some().then(|| {
                div()
                    .id("cal-details-join")
                    .mt(px(2.))
                    .py(px(5.))
                    .flex()
                    .justify_center()
                    .rounded(px(5.))
                    .bg(c::accent())
                    .text_color(c::on_accent())
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .hover(|s| s.bg(c::link()))
                    .on_click(cx.listener(move |this, _, window, cx| this.join(&ev, window, cx)))
                    .child("Beitreten")
            }))
    }
}

impl Render for CalendarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (a, b) = self.range();
        let days: Vec<Date> = (0..=(b - a).get_days() as i64).map(|i| add_days(a, i)).collect();
        let events = self.store.read(cx).data.calendar.clone();
        let selected = self.selected.as_deref().and_then(|id| self.event(id, cx));

        let content = match self.mode {
            Mode::Agenda => self.agenda(&days, &events, cx).into_any_element(),
            _ => self.grid(&days, &events, cx).into_any_element(),
        };

        div()
            .id("calendar-view")
            .key_context("Calendar")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, _, cx| this.on_key(ev, cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| window.focus(&this.focus, cx)))
            .relative()
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(c::bg())
            .child(self.toolbar(cx))
            .child(content)
            .children(selected.map(|e| self.details(&e, cx)))
    }
}
