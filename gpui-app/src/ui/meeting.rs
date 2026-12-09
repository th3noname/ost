//! Meeting pane (stage / gallery, controls, side panel) and the docked
//! mini tile.
//!
//! Video: engine frames (`teams_cli::calling::frames`) are drawn by
//! [`video::VideoTile`]. A single frame listener (installed once) marks
//! the *watched* keys dirty and wakes one task that notifies the hub at
//! most every 33 ms; tiles repaint only when their own key changed, convert
//! the frame to BGRA once, and free the previous texture.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use std::collections::{HashMap, HashSet};
use std::sync::Once;

use gpui_kit::*;

use crate::engine::Cmd;
use crate::model::{CallPhase, Meeting, PaneItem, Participant};
use crate::store::Store;
use crate::theme::{self, c};
use crate::ui::chat::ChatView;
use crate::ui::widgets::{avatar, dot, ghost_button, pill};
use crate::ui::workspace::Workspace;

actions!(ost_meeting, [ToggleMic, ToggleCamera, ToggleShare, ToggleHand]);

/// Frame-registry video drawing.
pub(crate) mod video {
    use std::collections::{HashMap, HashSet};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::Duration;

    use futures::StreamExt;
    use futures::channel::mpsc::{UnboundedSender, unbounded};
    use gpui_kit::*;
    use teams_cli::calling::frames;

    use crate::theme::{self, c};
    use crate::ui::widgets::initials;

    #[derive(Default)]
    struct Shared {
        /// Keys shown by a tile now (refcounted).
        watched: HashMap<String, usize>,
        /// Watched keys that got a frame since the last wake.
        dirty: HashSet<String>,
    }

    fn shared() -> &'static Mutex<Shared> {
        static S: OnceLock<Mutex<Shared>> = OnceLock::new();
        S.get_or_init(Mutex::default)
    }

    static WAKE_PENDING: AtomicBool = AtomicBool::new(false);

    /// Wakes the views of dirty keys, at most every 33 ms (~30 fps).
    pub struct Hub {
        dirty: HashSet<String>,
    }

    struct HubGlobal(Entity<Hub>);
    impl Global for HubGlobal {}

    /// The app's one hub; the first call installs the frame listener.
    pub fn hub(cx: &mut App) -> Entity<Hub> {
        if let Some(h) = cx.try_global::<HubGlobal>() {
            return h.0.clone();
        }
        let (tx, mut rx) = unbounded::<()>();
        install_listener(tx);
        let hub = cx.new(|_| Hub { dirty: HashSet::new() });
        let h = hub.downgrade();
        cx.spawn(async move |cx| {
            while rx.next().await.is_some() {
                let dirty = shared().lock().map(|mut s| std::mem::take(&mut s.dirty)).unwrap_or_default();
                WAKE_PENDING.store(false, Ordering::Release);
                if h.update(cx, |hub, cx| {
                    hub.dirty = dirty;
                    cx.notify();
                })
                .is_err()
                {
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(33)).await;
            }
        })
        .detach();
        cx.set_global(HubGlobal(hub.clone()));
        hub
    }

    fn install_listener(tx: UnboundedSender<()>) {
        frames::set_listener(move |key| {
            let Ok(mut s) = shared().lock() else { return };
            if !s.watched.contains_key(key) {
                return;
            }
            if !s.dirty.contains(key) {
                s.dirty.insert(key.to_string());
            }
            drop(s);
            if !WAKE_PENDING.swap(true, Ordering::AcqRel) {
                let _ = tx.unbounded_send(());
            }
        });
    }

    fn watch(key: &str, on: bool) {
        let Ok(mut s) = shared().lock() else { return };
        if on {
            *s.watched.entry(key.to_string()).or_insert(0) += 1;
        } else if let Some(n) = s.watched.get_mut(key) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                s.watched.remove(key);
            }
        }
    }

    /// One video surface: the latest frame of a registry key, or the
    /// initials of `name` when there is no video.
    pub struct VideoTile {
        key: Option<String>,
        name: String,
        contain: bool,
        /// Font size of the fallback initials.
        fallback_px: f32,
        shown: Option<Arc<RenderImage>>,
        seq: u64,
        _sub: Subscription,
    }

    impl VideoTile {
        pub fn new(hub: &Entity<Hub>, cx: &mut Context<Self>) -> Self {
            let sub = cx.observe(hub, |this, hub, cx| {
                if this.key.as_ref().is_some_and(|k| hub.read(cx).dirty.contains(k)) {
                    cx.notify();
                }
            });
            Self { key: None, name: String::new(), contain: false, fallback_px: 18., shown: None, seq: 0, _sub: sub }
        }

        /// Points the tile at a key (None = no video). No notify: the tile
        /// is drawn right after its parent's render.
        pub fn set(&mut self, key: Option<&str>, name: &str, fit: ObjectFit, fallback_px: f32) {
            if self.key.as_deref() != key {
                if let Some(old) = self.key.take() {
                    watch(&old, false);
                }
                if let Some(k) = key {
                    watch(k, true);
                    self.key = Some(k.to_string());
                }
                self.seq = 0;
            }
            if self.name != name {
                self.name = name.to_string();
            }
            self.contain = matches!(fit, ObjectFit::Contain);
            self.fallback_px = fallback_px;
        }

        /// Stops watching and frees the texture (tile not shown any more).
        pub fn release(&mut self, window: &mut Window) {
            if let Some(old) = self.key.take() {
                watch(&old, false);
            }
            self.seq = 0;
            if let Some(old) = self.shown.take() {
                let _ = window.drop_image(old);
            }
        }

        /// Takes the newest frame if it changed: one pass RGBA -> BGRA into
        /// a fresh buffer, the previous texture is freed.
        fn refresh(&mut self, window: &mut Window) {
            let Some(f) = self.key.as_deref().and_then(frames::latest) else {
                if let Some(old) = self.shown.take() {
                    let _ = window.drop_image(old);
                }
                return;
            };
            if f.seq == self.seq && self.shown.is_some() {
                return;
            }
            let t0 = std::time::Instant::now();
            let rgba = f.rgba();
            let mut bgra = rgba.as_ref().clone();
            for p in bgra.chunks_exact_mut(4) {
                p.swap(0, 2);
            }
            tracing::debug!(target: "fps", key = self.key.as_deref().unwrap_or(""), w = f.width, us = t0.elapsed().as_micros() as u64, "frame");
            let Some(buf) = image::RgbaImage::from_raw(f.width, f.height, bgra) else { return };
            let img = Arc::new(RenderImage::new([image::Frame::new(buf)]));
            if let Some(old) = self.shown.replace(img) {
                let _ = window.drop_image(old);
            }
            self.seq = f.seq;
        }
    }

    impl Render for VideoTile {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            self.refresh(window);
            let base = div().size_full().overflow_hidden().rounded(px(6.)).bg(c::hover());
            match &self.shown {
                Some(img_data) if self.key.is_some() => base.child(img(img_data.clone()).size_full().object_fit(if self.contain { ObjectFit::Contain } else { ObjectFit::Cover })),
                _ => base
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(self.fallback_px))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::avatar_color(&self.name))
                    .child(initials(&self.name)),
            }
        }
    }
}

use video::VideoTile;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Stage,
    Gallery,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Chat,
    People,
    Lobby,
}

/// Elapsed meeting time ("Sprint-Review · 23:41"), repainting once a second.
struct Elapsed {
    store: Entity<Store>,
    /// Pill (live colours) or plain bold text.
    pill: bool,
}

impl Elapsed {
    fn new(store: Entity<Store>, pill: bool, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_secs(1)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        Self { store, pill }
    }
}

/// What a call that is not (yet) connected says about itself.
fn phase_text(phase: CallPhase) -> Option<&'static str> {
    match phase {
        CallPhase::Ringing => Some("klingelt"),
        CallPhase::Calling => Some("Es klingelt …"),
        CallPhase::Connecting => Some("Verbindung wird aufgebaut …"),
        CallPhase::Lobby => Some("Du wartest in der Lobby …"),
        CallPhase::Connected => None,
    }
}

fn elapsed_text(started_ms: i64) -> String {
    let secs = ((jiff::Timestamp::now().as_millisecond() - started_ms) / 1000).max(0);
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}

impl Render for Elapsed {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(m) = self.store.read(cx).data.meeting.as_ref() else { return div() };
        let text = match phase_text(m.phase) {
            Some(t) => format!("{} · {t}", m.title),
            None => format!("{} · {}", m.title, elapsed_text(m.started_ms)),
        };
        if self.pill {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(8.))
                .py(px(2.))
                .rounded(px(4.))
                .bg(c::live_bg())
                .text_color(c::live())
                .text_size(px(theme::TEXT_SM))
                .font_weight(FontWeight::MEDIUM)
                .child(dot(c::live(), 7.))
                .child(text)
        } else {
            div().font_weight(FontWeight::SEMIBOLD).child(text)
        }
    }
}

pub struct MeetingView {
    id: String,
    store: Entity<Store>,
    ws: WeakEntity<Workspace>,
    mode: Mode,
    tab: Tab,
    hub: Entity<video::Hub>,
    tiles: HashMap<String, Entity<VideoTile>>,
    used: HashSet<String>,
    clock: Entity<Elapsed>,
    chat: Option<(String, Entity<ChatView>)>,
    /// The pane's width at the last paint (0 before the first).
    width: Rc<Cell<f32>>,
    /// Side panel shown or hidden by the user; None = by width.
    panel: Option<bool>,
    /// How many filmstrip slots fit (from the last paint's width).
    strip_slots: usize,
}

/// Below this pane width the side panel folds away by default.
const NARROW: f32 = 1000.;
const PANEL_W: f32 = 360.;
const STRIP_TILE_MIN: f32 = 120.;

static BIND: Once = Once::new();

enum ToggleKind {
    Mic,
    Camera,
    Share,
    Hand,
    Captions,
}

/// Flips a meeting switch optimistically and tells the engine.
fn toggle(store: &Entity<Store>, what: &ToggleKind, cx: &mut App) {
    store.update(cx, |s, cx| {
        let cmd = {
            let Some(m) = s.data.meeting.as_mut() else { return };
            match what {
                ToggleKind::Mic => {
                    m.muted = !m.muted;
                    Cmd::SetMuted(m.muted)
                }
                ToggleKind::Camera => {
                    m.camera_on = !m.camera_on;
                    Cmd::SetCamera(m.camera_on)
                }
                ToggleKind::Share => {
                    m.sharing = !m.sharing;
                    Cmd::SetSharing(m.sharing)
                }
                ToggleKind::Hand => {
                    m.hand_raised = !m.hand_raised;
                    Cmd::RaiseHand(m.hand_raised)
                }
                ToggleKind::Captions => {
                    m.captions_on = !m.captions_on;
                    cx.notify();
                    return;
                }
            }
        };
        s.send(cmd);
        cx.notify();
    });
}

impl MeetingView {
    pub fn new(id: String, store: Entity<Store>, ws: WeakEntity<Workspace>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        let hub = video::hub(cx);
        let app: &mut App = cx;
        BIND.call_once(|| {
            app.bind_keys([
                KeyBinding::new("ctrl-shift-m", ToggleMic, None),
                KeyBinding::new("ctrl-shift-o", ToggleCamera, None),
                KeyBinding::new("ctrl-shift-e", ToggleShare, None),
                KeyBinding::new("ctrl-shift-k", ToggleHand, None),
            ]);
            let s = store.clone();
            app.on_action(move |_: &ToggleMic, cx| toggle(&s, &ToggleKind::Mic, cx));
            let s = store.clone();
            app.on_action(move |_: &ToggleCamera, cx| toggle(&s, &ToggleKind::Camera, cx));
            let s = store.clone();
            app.on_action(move |_: &ToggleShare, cx| toggle(&s, &ToggleKind::Share, cx));
            let s = store.clone();
            app.on_action(move |_: &ToggleHand, cx| toggle(&s, &ToggleKind::Hand, cx));
        });
        let clock = cx.new(|cx| Elapsed::new(store.clone(), true, cx));
        Self { id, store, ws, mode: Mode::Stage, tab: Tab::Chat, hub, tiles: HashMap::new(), used: HashSet::new(), clock, chat: None, width: Rc::new(Cell::new(0.)), panel: None, strip_slots: 6 }
    }

    /// The (cached) tile entity of a slot, pointed at `key`.
    fn tile(&mut self, slot: &str, key: Option<&str>, name: &str, fit: ObjectFit, fallback: f32, cx: &mut Context<Self>) -> Entity<VideoTile> {
        self.used.insert(slot.to_string());
        let hub = self.hub.clone();
        let t = self.tiles.entry(slot.to_string()).or_insert_with(|| cx.new(|cx| VideoTile::new(&hub, cx))).clone();
        t.update(cx, |t, _| t.set(key, name, fit, fallback));
        t
    }

    /// A tile with its overlays: name, "stumm", "Hand", speaking ring.
    fn cell(&mut self, slot: &str, p: &Participant, fit: ObjectFit, fallback: f32, cx: &mut Context<Self>) -> Div {
        let key = if p.video_on { p.video_key.as_deref() } else { None };
        let t = self.tile(slot, key, &p.name, fit, fallback, cx);
        let ring = div().absolute().inset_0().rounded(px(6.));
        let ring = if p.speaking { ring.border_2().border_color(c::ok()) } else { ring.border_1().border_color(c::border()) };
        let mut d = div().relative().min_w_0().min_h_0().rounded(px(6.)).child(div().size_full().child(t)).child(ring).child(
            div()
                .absolute()
                .left(px(6.))
                .bottom(px(5.))
                .px(px(5.))
                .rounded(px(3.))
                .bg(c::bg())
                .text_size(px(theme::TEXT_XS))
                .child(p.name.clone()),
        );
        if p.muted {
            d = d.child(
                div()
                    .absolute()
                    .right(px(6.))
                    .bottom(px(5.))
                    .px(px(4.))
                    .rounded(px(3.))
                    .bg(c::danger_bg())
                    .text_color(rgb(0xF29C9C))
                    .text_size(px(10.))
                    .child("stumm"),
            );
        }
        if p.hand_raised {
            d = d.child(hand_tag().absolute().right(px(6.)).top(px(5.)));
        }
        d
    }

    #[allow(clippy::too_many_arguments)]
    fn control(&self, id: &'static str, label: String, keys: &'static str, bg: Option<Hsla>, border: Hsla, kind: ToggleKind, cx: &mut Context<Self>) -> Stateful<Div> {
        let store = self.store.clone();
        let mut b = div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(6.))
            .border_1()
            .border_color(border)
            .cursor_pointer()
            .hover(|s| s.bg(c::hover()))
            .on_click(cx.listener(move |_, _, _, cx| toggle(&store, &kind, cx)))
            .child(label);
        if let Some(bg) = bg {
            b = b.bg(bg);
        }
        if !keys.is_empty() {
            b = b.child(div().font_family(theme::MONO).text_size(px(10.)).text_color(c::text_faint()).child(keys));
        }
        b
    }

    /// Opens the meeting in its own window.
    fn detach(&mut self, cx: &mut Context<Self>) {
        let (id, store, ws) = (self.id.clone(), self.store.clone(), self.ws.clone());
        let title = store.read(cx).data.meeting.as_ref().map(|m| m.title.clone()).unwrap_or_else(|| "Meeting".into());
        let opts = WindowOptions {
            titlebar: Some(TitlebarOptions { title: Some(title.clone().into()), ..gpui_kit::component::TitleBar::title_bar_options() }),
            app_owns_titlebar_drag: true,
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1200.), px(760.)), cx))),
            ..Default::default()
        };
        gpui_kit::open_window(opts, cx, move |window, cx| {
            let view = cx.new(|cx| MeetingView::new(id, store, ws, window, cx));
            cx.new(|_| Detached { title: title.into(), view })
        })
        .detach_and_log_err(cx);
    }

    fn stage(&mut self, m: &Meeting, cx: &mut Context<Self>) -> Div {
        let people: Vec<Participant> = m.participants.iter().filter(|p| !p.in_lobby).cloned().collect();
        let mut col = div().flex_1().min_h_0().min_w_0().flex().flex_col().gap(px(10.)).p(px(12.));
        match self.mode {
            Mode::Gallery => {
                let shown: Vec<&Participant> = people.iter().take(9).collect();
                let rows = shown.len().div_ceil(3).max(1);
                let mut grid = div().flex_1().min_h_0().flex().flex_col().gap(px(8.));
                for r in 0..rows {
                    let mut row = div().flex_1().min_h_0().flex().gap(px(8.));
                    for p in shown.iter().skip(r * 3).take(3) {
                        let cell = self.cell(&format!("grid-{}", p.id), p, ObjectFit::Cover, 28., cx).flex_1();
                        row = row.child(cell);
                    }
                    grid = grid.child(row);
                }
                col = col.child(grid);
            }
            Mode::Stage => {
                let mut large_id: Option<String> = None;
                let large = if let Some((who, key)) = &m.share {
                    let t = self.tile("share", Some(key), who, ObjectFit::Contain, 28., cx);
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .rounded(px(8.))
                        .bg(c::surface())
                        .border_1()
                        .border_color(c::border())
                        .overflow_hidden()
                        .child(div().size_full().child(t))
                        .child(
                            div()
                                .absolute()
                                .left(px(10.))
                                .bottom(px(10.))
                                .px(px(8.))
                                .py(px(2.))
                                .rounded(px(4.))
                                .bg(c::bg())
                                .text_size(px(theme::TEXT_SM))
                                .child(format!("{who} teilt ihren Bildschirm")),
                        )
                        .child(
                            div()
                                .absolute()
                                .right(px(10.))
                                .top(px(10.))
                                .flex()
                                .gap(px(6.))
                                .child(overlay_button("zoom", "Zoom 100 %"))
                                .child(overlay_button("remote", "Steuerung anfragen")),
                        )
                } else {
                    let sp = people
                        .iter()
                        .find(|p| p.speaking)
                        .or_else(|| people.iter().find(|p| p.video_on))
                        .or_else(|| people.first());
                    match sp {
                        Some(p) => {
                            large_id = Some(p.id.clone());
                            self.cell("stage", p, ObjectFit::Cover, 56., cx).flex_1()
                        }
                        None => div().flex_1(),
                    }
                };
                col = col.child(large);
                let strip: Vec<&Participant> = people.iter().filter(|p| Some(&p.id) != large_id.as_ref()).collect();
                let slots = self.strip_slots.max(2);
                let (show, more) = if strip.len() > slots { (slots - 1, strip.len() - (slots - 1)) } else { (strip.len(), 0) };
                let mut row = div().flex_none().flex().items_stretch().gap(px(8.));
                for p in strip.iter().take(show) {
                    let cell = self.cell(&format!("strip-{}", p.id), p, ObjectFit::Cover, 18., cx).flex_1().min_w(px(STRIP_TILE_MIN)).aspect_ratio(16. / 9.);
                    row = row.child(cell);
                }
                if more > 0 {
                    row = row.child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .rounded(px(6.))
                            .bg(c::hover())
                            .border_1()
                            .border_color(c::border())
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c::text_faint())
                            .child(format!("+{more}"))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(6.))
                                    .bottom(px(5.))
                                    .px(px(5.))
                                    .rounded(px(3.))
                                    .bg(c::bg())
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(c::text())
                                    .font_weight(FontWeight::NORMAL)
                                    .child(format!("+{more} weitere")),
                            ),
                    );
                }
                col = col.child(row);
            }
        }
        if m.captions_on
            && let Some((who, text)) = &m.caption
        {
            col = col.child(
                div()
                    .flex_none()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .bg(c::composer())
                    .text_size(px(theme::TEXT_SM))
                    .child(
                        div()
                            .flex()
                            .gap(px(4.))
                            .whitespace_nowrap()
                            .child(div().flex_none().text_color(c::text_faint()).child(format!("{who}:")))
                            .child(div().min_w_0().truncate().child(text.clone())),
                    ),
            );
        }
        col
    }

    fn side_panel(&mut self, m: &Meeting, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let people: Vec<&Participant> = m.participants.iter().filter(|p| !p.in_lobby).collect();
        let lobby: Vec<&Participant> = m.participants.iter().filter(|p| p.in_lobby).collect();
        let cur = self.tab;
        let tab_btn = |id: &'static str, label: String, tab: Tab, cx: &mut Context<Self>| {
            let on = cur == tab;
            div()
                .id(id)
                .flex_1()
                .py(px(9.))
                .flex()
                .justify_center()
                .text_size(px(theme::TEXT_SM))
                .cursor_pointer()
                .border_b_2()
                .border_color(if on { c::accent() } else { gpui_kit::transparent_black() })
                .text_color(if on { c::text() } else { c::text_muted() })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tab = tab;
                    cx.notify();
                }))
                .child(label)
        };
        let tabs = div()
            .flex()
            .flex_none()
            .border_b_1()
            .border_color(c::border())
            .child(tab_btn("tab-chat", "Chat".into(), Tab::Chat, cx))
            .child(tab_btn("tab-people", format!("Teilnehmende {}", people.len()), Tab::People, cx))
            .child(tab_btn("tab-lobby", format!("Lobby {}", lobby.len()), Tab::Lobby, cx));

        let mut panel = div()
            .flex_none()
            .w(px(360.))
            .min_w(px(340.))
            .max_w(px(400.))
            .h_full()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(c::border())
            .bg(c::chrome())
            .child(tabs);

        if self.tab != Tab::Lobby
            && let Some(p) = lobby.first()
        {
            panel = panel.child(
                div()
                    .flex_none()
                    .mx(px(12.))
                    .mt(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(8.))
                    .border_1()
                    .border_color(c::border_strong())
                    .rounded(px(6.))
                    .text_size(px(theme::TEXT_SM))
                    .child(div().flex_1().child(format!("{} wartet in der Lobby", p.name)))
                    .child(admit_button("admit-banner", p.id.clone(), &self.store)),
            );
        }

        match self.tab {
            Tab::Chat => {
                if let Some(conv) = m.conv.clone() {
                    if self.chat.as_ref().map(|(c, _)| c) != Some(&conv) {
                        let (store, ws, cv) = (self.store.clone(), self.ws.clone(), conv.clone());
                        let e = cx.new(|cx| ChatView::new(PaneItem::Chat(cv), store, ws, window, cx).embedded());
                        self.chat = Some((conv, e));
                    }
                    if let Some((_, e)) = &self.chat {
                        let mut st = StyleRefinement::default();
                        st.size.width = Some(relative(1.).into());
                        st.size.height = Some(relative(1.).into());
                        panel = panel.child(div().flex_1().min_h_0().overflow_hidden().child(e.clone().cached(st)));
                    }
                } else {
                    panel = panel.child(div().p(px(12.)).text_color(c::text_faint()).child("Kein Meeting-Chat"));
                }
            }
            Tab::People => {
                let mut list = div().id("people").flex_1().min_h_0().overflow_y_scroll().p(px(8.)).flex().flex_col();
                for p in people {
                    list = list.child(person_row(p));
                }
                panel = panel.child(list);
            }
            Tab::Lobby => {
                let mut list = div().id("lobby").flex_1().min_h_0().overflow_y_scroll().p(px(8.)).flex().flex_col();
                if lobby.is_empty() {
                    list = list.child(div().p(px(8.)).text_color(c::text_faint()).child("Niemand wartet in der Lobby."));
                }
                for p in lobby {
                    let id = SharedString::from(format!("admit-{}", p.id));
                    list = list.child(person_row(p).child(admit_button(id, p.id.clone(), &self.store)));
                }
                panel = panel.child(list);
            }
        }
        panel
    }
}

fn hand_tag() -> Div {
    div()
        .px(px(4.))
        .rounded(px(3.))
        .bg(c::live())
        .text_color(c::on_accent())
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .child("Hand")
}

fn overlay_button(id: &'static str, label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(8.))
        .py(px(2.))
        .rounded(px(4.))
        .bg(c::bg())
        .text_size(px(theme::TEXT_SM))
        .cursor_pointer()
        .hover(|s| s.bg(c::hover()))
        .child(label)
}

fn admit_button(id: impl Into<ElementId>, pid: String, store: &Entity<Store>) -> Stateful<Div> {
    let store = store.clone();
    div()
        .id(id.into())
        .flex_none()
        .px(px(10.))
        .py(px(2.))
        .rounded(px(4.))
        .bg(c::accent())
        .text_color(c::on_accent())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(theme::TEXT_SM))
        .cursor_pointer()
        .on_click(move |_, _, cx| {
            // No engine command for admitting yet: optimistic only.
            store.update(cx, |s, cx| {
                if let Some(p) = s.data.meeting.as_mut().and_then(|m| m.participants.iter_mut().find(|p| p.id == pid)) {
                    p.in_lobby = false;
                }
                cx.notify();
            });
        })
        .child("Zulassen")
}

fn person_row(p: &Participant) -> Div {
    let mut d = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(6.))
        .py(px(5.))
        .rounded(px(5.))
        .hover(|s| s.bg(c::hover()))
        .child(avatar(&p.name, 24., false))
        .child(div().flex_1().min_w_0().truncate().text_size(px(theme::TEXT)).child(p.name.clone()));
    if p.hand_raised {
        d = d.child(hand_tag());
    }
    if p.muted {
        d = d.child(div().px(px(4.)).rounded(px(3.)).bg(c::danger_bg()).text_color(rgb(0xF29C9C)).text_size(px(10.)).child("stumm"));
    }
    d
}

/// The meeting in its own window: a title bar (move, window buttons) above
/// the pane.
struct Detached {
    title: SharedString,
    view: Entity<MeetingView>,
}

impl Render for Detached {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                gpui_kit::component::TitleBar::new()
                    .h(px(theme::TITLE_BAR_H))
                    .pl(px(12.))
                    .bg(c::chrome())
                    .border_color(c::border())
                    .child(div().text_color(c::text()).font_weight(FontWeight::SEMIBOLD).child(self.title.clone())),
            )
            .child(div().flex_1().min_h_0().child(self.view.clone()))
    }
}

impl Render for MeetingView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.used.clear();
        let root = div().size_full().flex().flex_col().bg(c::bg()).text_color(c::text()).text_size(px(theme::TEXT)).font_family(theme::FONT);
        let Some(m) = self.store.read(cx).data.meeting.clone() else {
            // Meeting over: free textures.
            let tiles: Vec<_> = self.tiles.drain().map(|(_, t)| t).collect();
            for t in tiles {
                t.update(cx, |t, _| t.release(window));
            }
            return root.items_center().justify_center().text_color(c::text_faint()).child("Kein laufendes Meeting");
        };
        // Ringing, connecting or waiting in the lobby: no stage yet.
        if let Some(text) = phase_text(m.phase) {
            let store = self.store.clone();
            // A ringing call: the answer card (the workspace overlays the same).
            if let Some(call) = m.incoming.as_ref().filter(|_| m.phase == CallPhase::Ringing) {
                return root.items_center().justify_center().child(crate::ui::call::card(call, &store));
            }
            let label = text;
            let mut col = root.items_center().justify_center().gap(px(14.)).child(avatar(&m.title, 72., false)).child(
                div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(m.title.clone()),
            );
            col = col.child(div().text_color(c::text_muted()).child(label));
            if m.phase != CallPhase::Ringing {
                col = col.child(
                    div()
                        .id("c-cancel")
                        .px(px(14.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(c::danger())
                        .text_color(rgb(0xFFFFFF))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .on_click(move |_, _, cx| store.update(cx, |s, _| s.send(Cmd::LeaveMeeting)))
                        .child(if m.phase == CallPhase::Lobby { "Verlassen" } else { "Abbrechen" }),
                );
            }
            return col;
        }
        let w = self.width.get();
        let narrow = w > 0. && w < NARROW;
        let show_panel = self.panel.unwrap_or(!narrow);
        if w > 0. {
            let stage_w = w - if show_panel { PANEL_W } else { 0. } - 24.;
            self.strip_slots = ((stage_w + 8.) / (STRIP_TILE_MIN + 8.)).floor().max(2.) as usize;
        }

        let header = div()
            .flex_none()
            .h(px(theme::TAB_BAR_H))
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(12.))
            .border_b_1()
            .border_color(c::border())
            .bg(c::chrome())
            .child(self.clock.clone())
            .when(!narrow, |d| d.child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(c::text_faint())
                    .child(format!("Aufnahme aus · Untertitel {}", if m.captions_on { "an" } else { "aus" })),
            ))
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(pill("mode-stage", "Bühne", self.mode == Mode::Stage).on_click(cx.listener(|this, _, _, cx| {
                        this.mode = Mode::Stage;
                        cx.notify();
                    })))
                    .child(pill("mode-gallery", "Galerie 3×3", self.mode == Mode::Gallery).on_click(cx.listener(|this, _, _, cx| {
                        this.mode = Mode::Gallery;
                        cx.notify();
                    })))
                    .child(pill("panel", "Seitenleiste", show_panel).on_click(cx.listener(move |this, _, _, cx| {
                        this.panel = Some(!show_panel);
                        cx.notify();
                    })))
                    .child(pill("detach", "Ablösen", false).on_click(cx.listener(|this, _, _, cx| this.detach(cx)))),
            );

        let stage = self.stage(&m, cx);

        let plain: Hsla = rgb(0x2A2E36).into();
        let (mic_label, mic_bg, mic_border): (&str, Option<Hsla>, Hsla) =
            if m.muted { ("Mikro aus", Some(c::danger_bg()), rgb(0x5A3030).into()) } else { ("Mikro an", None, plain) };
        let on_bg = |on: bool| on.then(c::hover);
        let store = self.store.clone();
        let controls = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(12.))
            .py(px(10.))
            .border_t_1()
            .border_color(c::border())
            .bg(c::chrome())
            .when(narrow, |d| d.flex_wrap())
            .child(self.control("c-mic", mic_label.into(), "⌃⇧M", mic_bg, mic_border, ToggleKind::Mic, cx))
            .child(self.control("c-cam", "Kamera".into(), "⌃⇧O", on_bg(m.camera_on), plain, ToggleKind::Camera, cx))
            .child(self.control("c-share", "Teilen".into(), "⌃⇧E", on_bg(m.sharing), plain, ToggleKind::Share, cx))
            .child(self.control("c-hand", "Hand".into(), "⌃⇧K", on_bg(m.hand_raised), plain, ToggleKind::Hand, cx))
            .child(self.control("c-cc", "Untertitel".into(), "", on_bg(m.captions_on), plain, ToggleKind::Captions, cx))
            .child(div().id("c-dev").flex().items_center().px(px(10.)).py(px(6.)).rounded(px(6.)).border_1().border_color(plain).child("Geräte"))
            .child(
                div()
                    .id("c-leave")
                    .ml_auto()
                    .px(px(14.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .bg(c::danger())
                    .text_color(rgb(0xFFFFFF))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .on_click(move |_, _, cx| store.update(cx, |s, _| s.send(Cmd::LeaveMeeting)))
                    .child("Verlassen"),
            );

        let side = show_panel.then(|| self.side_panel(&m, window, cx));
        // Measure the pane: the layout above depends on its width.
        let (cell, me) = (self.width.clone(), cx.entity().downgrade());
        let measure = canvas(
            move |bounds, _, cx| {
                let nw = f32::from(bounds.size.width);
                if (nw - cell.get()).abs() >= 1. {
                    cell.set(nw);
                    let me = me.clone();
                    cx.defer(move |cx| {
                        let _ = me.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();

        // Free tiles that are no longer shown (their video stops being watched).
        let stale: Vec<String> = self.tiles.keys().filter(|k| !self.used.contains(*k)).cloned().collect();
        for k in stale {
            if let Some(t) = self.tiles.remove(&k) {
                t.update(cx, |t, _| t.release(window));
            }
        }

        root.relative().child(measure).child(header).child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(div().flex_1().min_w_0().flex().flex_col().child(stage).child(controls))
                .children(side),
        )
    }
}

struct DockedCache(Entity<Docked>);
impl Global for DockedCache {}

/// The docked mini tile shown in the focused pane while a meeting runs but
/// no pane shows it. One shared entity (cached as a global).
pub fn docked(store: &Entity<Store>, ws: WeakEntity<Workspace>, cx: &mut App) -> Option<AnyElement> {
    // (A ringing call shows its card, not a meeting.)
    store.read(cx).data.meeting.as_ref().filter(|m| m.phase != CallPhase::Ringing)?;
    let e = match cx.try_global::<DockedCache>() {
        Some(g) => g.0.clone(),
        None => {
            let store = store.clone();
            let e = cx.new(|cx| Docked::new(store, ws, cx));
            cx.set_global(DockedCache(e.clone()));
            e
        }
    };
    Some(e.into_any_element())
}

struct Docked {
    store: Entity<Store>,
    ws: WeakEntity<Workspace>,
    tile: Entity<VideoTile>,
    clock: Entity<Elapsed>,
}

impl Docked {
    fn new(store: Entity<Store>, ws: WeakEntity<Workspace>, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        let hub = video::hub(cx);
        let tile = cx.new(|cx| VideoTile::new(&hub, cx));
        let clock = cx.new(|cx| Elapsed::new(store.clone(), false, cx));
        Self { store, ws, tile, clock }
    }
}

impl Render for Docked {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(m) = self.store.read(cx).data.meeting.clone() else {
            self.tile.update(cx, |t, _| t.release(window));
            return div();
        };
        let people: Vec<&Participant> = m.participants.iter().filter(|p| !p.in_lobby).collect();
        let sp = people.iter().find(|p| p.speaking).or_else(|| people.iter().find(|p| p.video_on)).or(people.first());
        let (key, name) = sp.map(|p| (if p.video_on { p.video_key.clone() } else { None }, p.name.clone())).unwrap_or_default();
        self.tile.update(cx, |t, _| t.set(key.as_deref(), &name, ObjectFit::Cover, 16.));
        let id = m.id.clone();
        let store = self.store.clone();
        let line = format!("{} Teilnehmende · {}", people.len(), if m.muted { "Mikro aus" } else { "Mikro an" });
        div()
            .mx(px(16.))
            .mb(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .p(px(8.))
            .border_1()
            .border_color(c::live())
            .rounded(px(8.))
            .bg(rgb(0x1A1712))
            .text_color(c::text())
            .child(div().flex_none().w(px(120.)).h(px(68.)).child(self.tile.clone()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.clock.clone())
                    .child(div().text_size(px(theme::TEXT_SM)).text_color(c::text_muted()).child(line)),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .id("dock-open")
                            .px(px(10.))
                            .py(px(3.))
                            .rounded(px(5.))
                            .bg(c::live())
                            .text_color(c::on_accent())
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let id = id.clone();
                                this.ws.update(cx, |ws, cx| ws.open(PaneItem::Meeting(id), false, window, cx)).ok();
                            }))
                            .child("Öffnen"),
                    )
                    .child(
                        ghost_button("dock-leave", "Verlassen")
                            .border_color(rgb(0x4A3F30))
                            .on_click(move |_, _, cx| store.update(cx, |s, _| s.send(Cmd::LeaveMeeting))),
                    ),
            )
    }
}
