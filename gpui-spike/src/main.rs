//! Feasibility spike: a GPUI (gpui-kit) front end over the OST engine.
//!
//! Checks three things, nothing more (no design):
//! 1. tokio-based engine + GPUI's own executor in one process, results
//!    bridged into GPUI entities (chat list through the engine's
//!    command/response backend, as the TUI uses it).
//! 2. The engine's video path (`calling::frames` registry + listener)
//!    drawn in a GPUI element at 30 fps, measuring how fast GPUI's
//!    `RenderImage` path really is on Linux.
//! 3. gpui-kit components (Label, Button, Input) in the same window.
//!
//! Flags: `--seconds N` closes the app after N seconds and prints stats;
//! `--size WxH` sets the synthetic video resolution (default 1280x720).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::*;

use teams_cli::api;
use teams_cli::calling::frames;
use teams_cli::api::client::TeamsClient;
use teams_cli::event_hub::{self, EventKind};

const VIDEO_KEY: &str = "spike";

/// What the engine side tells the UI.
enum EngineEvent {
    Status(String),
    Chats(Vec<api::ChatInfo>),
    VideoFrame,
}

static PUBLISHED: AtomicU64 = AtomicU64::new(0);

struct Spike {
    status: SharedString,
    chats: Vec<api::ChatInfo>,
    input: Entity<InputState>,
    sent: Vec<SharedString>,
    // video
    shown: Option<Arc<RenderImage>>,
    shown_seq: u64,
    frames_drawn: u64,
    upload_time: Duration,
    started: Instant,
    last_report: Instant,
    last_drawn: u64,
    fps: f64,
}

impl Spike {
    fn new(window: &mut Window, cx: &mut Context<Self>, rx: mpsc::UnboundedReceiver<EngineEvent>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Nachricht (lokal, wird nicht gesendet)"));
        cx.spawn(async move |this, cx| {
            let mut rx = rx;
            while let Some(ev) = rx.next().await {
                // Coalesce bursts of frame notifications into one repaint.
                let alive = this
                    .update(cx, |this, cx| {
                        match ev {
                            EngineEvent::Status(s) => this.status = s.into(),
                            EngineEvent::Chats(c) => this.chats = c,
                            EngineEvent::VideoFrame => {}
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
        let now = Instant::now();
        Self {
            status: "Engine startet…".into(),
            chats: Vec::new(),
            input,
            sent: Vec::new(),
            shown: None,
            shown_seq: 0,
            frames_drawn: 0,
            upload_time: Duration::ZERO,
            started: now,
            last_report: now,
            last_drawn: 0,
            fps: 0.0,
        }
    }

    /// Takes the newest engine frame; builds a new BGRA RenderImage when it
    /// changed and frees the previous texture.
    fn update_video(&mut self, window: &mut Window) {
        let Some(f) = frames::latest(VIDEO_KEY) else { return };
        if f.seq == self.shown_seq {
            return;
        }
        let t = Instant::now();
        let rgba = f.rgba();
        let mut bgra = rgba.as_ref().clone();
        for px in bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        let Some(buf) = image::RgbaImage::from_raw(f.width, f.height, bgra) else { return };
        let img = Arc::new(RenderImage::new([image::Frame::new(buf)]));
        if let Some(old) = self.shown.replace(img) {
            let _ = window.drop_image(old);
        }
        self.upload_time += t.elapsed();
        self.shown_seq = f.seq;
        self.frames_drawn += 1;
        if self.last_report.elapsed() >= Duration::from_secs(1) {
            let dt = self.last_report.elapsed().as_secs_f64();
            self.fps = (self.frames_drawn - self.last_drawn) as f64 / dt;
            self.last_drawn = self.frames_drawn;
            self.last_report = Instant::now();
        }
    }

    fn report(&self) -> String {
        let secs = self.started.elapsed().as_secs_f64();
        let published = PUBLISHED.load(Ordering::Relaxed);
        format!(
            "video: {} published, {} drawn in {:.1}s (now {:.1} fps), {:.2} ms CPU/frame for BGRA+RenderImage",
            published,
            self.frames_drawn,
            secs,
            self.fps,
            if self.frames_drawn > 0 {
                self.upload_time.as_secs_f64() * 1000.0 / self.frames_drawn as f64
            } else {
                0.0
            }
        )
    }
}

impl Render for Spike {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.update_video(window);
        let chats = div()
            .id("chats")
            .flex()
            .flex_col()
            .gap_1()
            .w(px(320.))
            .h_full()
            .overflow_y_scroll()
            .children(self.chats.iter().map(|c| {
                div()
                    .p_2()
                    .border_b_1()
                    .child(Label::new(c.name.clone()))
                    .child(
                        div()
                            .text_xs()
                            .child(c.last_message_preview.clone().unwrap_or_default()),
                    )
            }));
        let video = match &self.shown {
            Some(frame) => img(frame.clone()).w(px(640.)).h(px(360.)).into_any_element(),
            None => div().w(px(640.)).h(px(360.)).child("kein Frame").into_any_element(),
        };
        let input = self.input.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .p_2()
            .gap_2()
            .child(Label::new(self.status.clone()))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .flex_1()
                    .child(chats)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(video)
                            .child(Label::new(self.report()))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(div().w(px(500.)).child(Input::new(&self.input)))
                                    .child(Button::new("send").label("Senden").on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            let text = input.read(cx).value().to_string();
                                            if !text.is_empty() {
                                                this.sent.push(text.into());
                                                input.update(cx, |s, cx| s.set_value("", window, cx));
                                            }
                                        },
                                    ))),
                            )
                            .children(self.sent.iter().map(|s| Label::new(s.clone()))),
                    ),
            )
    }
}

/// Synthetic camera: publishes moving-gradient RGBA frames into the
/// engine's frame registry at 30 fps, as the decoder thread does in a call.
fn start_video_source(w: u32, h: u32) {
    std::thread::spawn(move || {
        let mut t: u32 = 0;
        let tick = Duration::from_millis(33);
        loop {
            let start = Instant::now();
            let mut rgba = vec![255u8; (w * h * 4) as usize];
            for y in 0..h {
                for x in 0..w {
                    let i = ((y * w + x) * 4) as usize;
                    rgba[i] = ((x + t * 4) & 0xff) as u8;
                    rgba[i + 1] = ((y + t * 2) & 0xff) as u8;
                    rgba[i + 2] = ((x ^ y) & 0xff) as u8;
                }
            }
            frames::publish(VIDEO_KEY, w, h, rgba);
            PUBLISHED.fetch_add(1, Ordering::Relaxed);
            t = t.wrapping_add(1);
            if let Some(rest) = tick.checked_sub(start.elapsed()) {
                std::thread::sleep(rest);
            }
        }
    });
}

/// Engine side on its own tokio runtime: signed-in check, chat list
/// straight from the engine API, Trouter push → reload (as the TUI does).
fn start_engine(rt: &tokio::runtime::Runtime, tx: mpsc::UnboundedSender<EngineEvent>) {
    rt.spawn(async move {
        if !teams_cli::auth::has_credentials() {
            let _ = tx.unbounded_send(EngineEvent::Status(
                "Engine läuft (tokio), aber nicht angemeldet: `teams-cli login` ausführen, dann erscheinen hier Chats".into(),
            ));
            return;
        }
        let _ = tx.unbounded_send(EngineEvent::Status("Angemeldet, lade Chats…".into()));
        let mut events = event_hub::subscribe();
        tokio::spawn(async {
            let opts = teams_cli::trouter::ListenOptions {
                better_together: false,
                ..teams_cli::trouter::ListenOptions::EMBEDDED
            };
            let _ = teams_cli::trouter::listen(opts, std::future::pending).await;
        });
        loop {
            let ev = match TeamsClient::new().await {
                Err(e) => EngineEvent::Status(format!("Client: {e:#}")),
                Ok(client) => match api::list_chats_data(&client, 50).await {
                    Ok(c) => {
                        let n = c.len();
                        let _ = tx.unbounded_send(EngineEvent::Chats(c));
                        EngineEvent::Status(format!("{n} Chats geladen, Push aktiv"))
                    }
                    Err(e) => EngineEvent::Status(format!("Chats: {e:#}")),
                },
            };
            if tx.unbounded_send(ev).is_err() {
                return;
            }
            // Wait for a chat push (or a lag) before reloading.
            loop {
                match events.recv().await {
                    Ok(ev) if ev.kind == EventKind::Chat => break,
                    Ok(_) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => break,
                    Err(_) => return,
                }
            }
        }
    });
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let seconds: Option<u64> = arg("--seconds").and_then(|s| s.parse().ok());
    let (vw, vh) = arg("--size")
        .and_then(|s| s.split_once('x').map(|(a, b)| (a.parse().ok(), b.parse().ok())))
        .and_then(|(a, b)| Some((a?, b?)))
        .unwrap_or((1280u32, 720u32));

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let (tx, rx) = mpsc::unbounded();

    let video_tx = tx.clone();
    frames::set_listener(move |key| {
        if key == VIDEO_KEY {
            let _ = video_tx.unbounded_send(EngineEvent::VideoFrame);
        }
    });
    start_engine(&rt, tx);
    start_video_source(vw, vh);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let opts = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1100.), px(700.)), cx))),
                ..Default::default()
            };
            let rx = std::cell::RefCell::new(Some(rx));
            let task = gpui_kit::open_window(opts, cx, move |window, cx| {
                let rx = rx.borrow_mut().take().expect("one window");
                cx.new(|cx| Spike::new(window, cx, rx))
            });
            cx.spawn(async move |cx| {
                let (_, view) = task.await?;
                if let Some(s) = seconds {
                    cx.background_executor().timer(Duration::from_secs(s)).await;
                    let report = view.read_with(cx, |v, _| v.report());
                    println!("{report}");
                    cx.update(|cx| cx.quit());
                }
                anyhow::Ok(())
            })
            .detach();
        });
    drop(rt);
}
