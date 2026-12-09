//! Settings pane: the account (sign out), the audio and camera devices,
//! and the video background. Choices apply at once (the engine's
//! process-wide setters) and are saved in `desktop.json`, which the Qt
//! client reads and writes too (`engine::prefs`).
//!
//! Keys: Tab / Shift+Tab move between the controls, Enter or Space opens a
//! dropdown or presses a button, arrows choose in an open dropdown.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui_kit::component::{Disableable as _, IndexPath};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use teams_cli::calling::webrtc_video::CameraPreview;

use crate::engine::effects::{self, Bg};
use crate::engine::prefs::{self, Devices, Prefs};
use crate::engine::Cmd;
use crate::store::Store;
use crate::theme::{self, c};
use crate::ui::meeting::video::{self, VideoTile};

type Dropdown = Entity<SelectState<SearchableVec<String>>>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Mic,
    Speaker,
    Camera,
    Ringer,
}

const KINDS: [Kind; 4] = [Kind::Mic, Kind::Speaker, Kind::Camera, Kind::Ringer];

impl Kind {
    fn ix(self) -> usize {
        self as usize
    }
}

/// One entry of a dropdown; `value` None = the system's choice (or none).
#[derive(Clone, Debug, PartialEq)]
struct Choice {
    label: String,
    value: Option<String>,
}

const DEFAULT_LABEL: &str = "Standard (System)";
const NO_RINGER_LABEL: &str = "Kein zusätzliches Gerät";
/// Marks a choice that is an inactive output (its index follows).
const PORT: &str = "\u{1}port:";

/// The dropdown entries of a kind and which one is saved. A saved device
/// that isn't there (unplugged) is added so the choice stays visible.
fn choices(kind: Kind, devices: &Devices, prefs: &Prefs) -> (Vec<Choice>, usize) {
    let (first, key, items): (&str, &str, Vec<(String, String)>) = match kind {
        Kind::Mic => (DEFAULT_LABEL, "micDevice", devices.mics.iter().map(|n| (n.clone(), n.clone())).collect()),
        Kind::Speaker => (DEFAULT_LABEL, "speakerDevice", devices.speakers.iter().map(|n| (n.clone(), n.clone())).collect()),
        Kind::Camera => (DEFAULT_LABEL, "cameraDevice", devices.cameras.iter().map(|(id, n)| (n.clone(), id.clone())).collect()),
        Kind::Ringer => (NO_RINGER_LABEL, "secondaryRinger", devices.speakers.iter().map(|n| (n.clone(), n.clone())).collect()),
    };
    let mut list = vec![Choice { label: first.into(), value: None }];
    list.extend(items.into_iter().map(|(label, value)| Choice { label, value: Some(value) }));
    // Monitors etc. behind another profile of their card (switched to when chosen).
    if matches!(kind, Kind::Speaker | Kind::Ringer) {
        list.extend(devices.inactive_outputs.iter().enumerate().map(|(i, o)| Choice {
            label: o.label.clone(),
            value: Some(format!("{PORT}{i}")),
        }));
    }
    let saved = prefs::text(prefs, key);
    let at = match &saved {
        None => 0,
        Some(v) => match list.iter().position(|c| c.value.as_deref() == Some(v)) {
            Some(i) => i,
            None => {
                list.push(Choice { label: format!("{v} (nicht angeschlossen)"), value: Some(v.clone()) });
                list.len() - 1
            }
        },
    };
    // Dropdown entries are told apart by their label.
    let mut seen = std::collections::HashSet::new();
    for c in &mut list {
        while !seen.insert(c.label.clone()) {
            c.label.push('\u{200b}');
        }
    }
    (list, at)
}

#[allow(dead_code)] // the camera preview is held to be dropped
enum Preview {
    Off,
    Starting,
    On(Option<CameraPreview>),
}

pub struct SettingsView {
    store: Entity<Store>,
    focus: FocusHandle,
    prefs: Prefs,
    devices: Option<Devices>,
    drops: [Dropdown; 4],
    choices: [Vec<Choice>; 4],
    message: Option<String>,
    preview: Preview,
    tile: Entity<VideoTile>,
    last_render: Instant,
    /// The picture file chosen in this session (shown by its name).
    picture_name: Option<String>,
    picking: bool,
    _subs: Vec<Subscription>,
}

impl SettingsView {
    pub fn new(store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut subs = vec![cx.observe(&store, |_, _, cx| cx.notify())];
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let drops: [Dropdown; 4] = KINDS.map(|_| {
            cx.new(|cx| SelectState::new(SearchableVec::new(vec![DEFAULT_LABEL.to_string()]), Some(IndexPath::new(0)), window, cx))
        });
        for (kind, d) in KINDS.into_iter().zip(&drops) {
            subs.push(cx.subscribe_in(d, window, move |this, _, ev: &SelectEvent<SearchableVec<String>>, window, cx| {
                let SelectEvent::Confirm(label) = ev;
                if let Some(label) = label {
                    this.picked(kind, label, window, cx);
                }
            }));
        }
        let hub = video::hub(cx);
        let tile = cx.new(|cx| VideoTile::new(&hub, cx));
        // Listing devices may take a moment (PipeWire): off the UI thread.
        cx.spawn_in(window, async move |this, cx| {
            let devices = cx.background_executor().spawn(async { prefs::list_devices() }).await;
            this.update_in(cx, |this, window, cx| this.set_devices(devices, window, cx)).ok();
        })
        .detach();
        Self {
            store,
            focus,
            prefs: prefs::read(),
            devices: None,
            drops,
            choices: Default::default(),
            message: None,
            preview: Preview::Off,
            tile,
            last_render: Instant::now(),
            picture_name: None,
            picking: false,
            _subs: subs,
        }
    }

    fn set_devices(&mut self, devices: Devices, window: &mut Window, cx: &mut Context<Self>) {
        for kind in KINDS {
            let (list, at) = choices(kind, &devices, &self.prefs);
            let labels: Vec<String> = list.iter().map(|c| c.label.clone()).collect();
            self.drops[kind.ix()].update(cx, |s, cx| {
                s.set_items(SearchableVec::new(labels), window, cx);
                s.set_selected_index(Some(IndexPath::new(at)), window, cx);
            });
            self.choices[kind.ix()] = list;
        }
        self.devices = Some(devices);
        cx.notify();
    }

    fn picked(&mut self, kind: Kind, label: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(choice) = self.choices[kind.ix()].iter().find(|c| c.label == label).cloned() else { return };
        let v = choice.value.as_deref();
        // An output behind another card profile: switch the card, then
        // choose the speaker that appears, and list the devices again.
        if let Some(i) = v.and_then(|v| v.strip_prefix(PORT)).and_then(|i| i.parse::<usize>().ok()) {
            let Some(o) = self.devices.as_ref().and_then(|d| d.inactive_outputs.get(i)).cloned() else { return };
            self.message = Some(format!("{} wird aktiviert …", o.label));
            cx.notify();
            cx.spawn_in(window, async move |this, cx| {
                let r = cx.background_executor().spawn(async move { prefs::activate_output(&o) }).await;
                let devices = cx.background_executor().spawn(async { prefs::list_devices() }).await;
                this.update_in(cx, |this, window, cx| {
                    match r {
                        Ok(name) => {
                            let saved = if kind == Kind::Ringer { prefs::choose_ringer(Some(&name)) } else { prefs::choose_speaker(Some(&name)) };
                            this.saved(saved, cx);
                        }
                        Err(e) => this.message = Some(e),
                    }
                    this.set_devices(devices, window, cx);
                })
                .ok();
            })
            .detach();
            return;
        }
        let r = match kind {
            Kind::Mic => prefs::choose_mic(v),
            Kind::Speaker => prefs::choose_speaker(v),
            Kind::Camera => prefs::choose_camera(v),
            Kind::Ringer => prefs::choose_ringer(v),
        };
        self.saved(r, cx);
        if kind == Kind::Camera && matches!(self.preview, Preview::On(_)) {
            self.stop_preview();
            self.start_preview(cx);
        }
    }

    /// Remembers the outcome of saving and reloads the settings.
    fn saved(&mut self, r: std::io::Result<()>, cx: &mut Context<Self>) {
        self.message = r.err().map(|e| format!("Einstellung nicht gespeichert: {e}"));
        self.prefs = prefs::read();
        cx.notify();
    }

    fn set_background(&mut self, b: Bg, cx: &mut Context<Self>) {
        let r = prefs::update(&effects::changes(&b));
        self.saved(r, cx);
        effects::apply(&self.prefs);
    }

    fn pick_picture(&mut self, cx: &mut Context<Self>) {
        if self.picking {
            return;
        }
        self.picking = true;
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Hintergrundbild wählen".into()) });
        cx.spawn(async move |this, cx| {
            let path: Option<PathBuf> = rx.await.ok().and_then(|r| r.ok()).flatten().and_then(|p| p.into_iter().next());
            let Some(path) = path else {
                this.update(cx, |this, cx| {
                    this.picking = false;
                    cx.notify();
                })
                .ok();
                return;
            };
            let src = path.clone();
            let imported = cx.background_executor().spawn(async move { effects::import_picture(&src, &effects::uploads_dir()) }).await;
            this.update(cx, |this, cx| {
                this.picking = false;
                match imported {
                    Ok(id) => {
                        this.picture_name = path.file_name().map(|n| n.to_string_lossy().to_string());
                        this.set_background(Bg::Picture(id), cx);
                    }
                    Err(e) => {
                        this.message = Some(e);
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn start_preview(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.preview, Preview::Off) {
            return;
        }
        if self.store.read(cx).data.meeting.is_some() {
            self.message = Some("Die Vorschau geht nicht während eines Anrufs.".into());
            cx.notify();
            return;
        }
        self.message = None;
        if prefs::is_demo() {
            crate::demo::preview_frame();
            self.preview = Preview::On(None);
        } else {
            self.preview = Preview::Starting;
            let device = crate::engine::devices::camera_device();
            cx.spawn(async move |this, cx| {
                let started = cx.background_executor().spawn(async move { CameraPreview::start(device) }).await;
                this.update(cx, |this, cx| {
                    if !matches!(this.preview, Preview::Starting) {
                        return; // stopped meanwhile: dropping `started` closes the camera
                    }
                    match started {
                        Ok(p) => this.preview = Preview::On(Some(p)),
                        Err(e) => {
                            this.preview = Preview::Off;
                            this.message = Some(format!("Kamera lässt sich nicht öffnen: {e}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        self.watch_visible(cx);
        cx.notify();
    }

    fn stop_preview(&mut self) {
        self.preview = Preview::Off; // dropping the CameraPreview closes the camera
        teams_cli::calling::frames::clear("self");
    }

    /// Ends the preview once the view isn't drawn any more (another tab
    /// shows): the camera must not stay open behind it.
    fn watch_visible(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(500)).await;
                let keep = this
                    .update(cx, |this, cx| {
                        if matches!(this.preview, Preview::Off) {
                            return false;
                        }
                        if this.last_render.elapsed() > Duration::from_millis(900) {
                            this.stop_preview();
                        } else {
                            cx.notify(); // draws it again: proves it is shown
                        }
                        cx.notify();
                        !matches!(this.preview, Preview::Off)
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }

    // ---- rendering ----

    fn section(title: &'static str, rows: Vec<AnyElement>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(16.))
            .rounded(px(8.))
            .border_1()
            .border_color(c::border())
            .bg(c::surface())
            .child(div().text_size(px(theme::TEXT)).font_weight(FontWeight::SEMIBOLD).text_color(c::text()).child(title))
            .children(rows)
    }

    fn row(label: &'static str, control: impl IntoElement) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .child(div().w(px(170.)).flex_none().text_size(px(theme::TEXT_SM)).text_color(c::text_muted()).child(label))
            .child(div().flex().items_center().gap(px(8.)).child(control))
            .into_any_element()
    }

    fn dropdown(&self, kind: Kind, id: &'static str) -> Select<SearchableVec<String>> {
        Select::new(&self.drops[kind.ix()]).id(id).w(px(340.)).placeholder(DEFAULT_LABEL).disabled(self.devices.is_none())
    }

    fn pick_button(id: &'static str, label: &'static str, on: bool) -> Button {
        let b = Button::new(id).label(label);
        if on { b.primary() } else { b.outline() }
    }

    fn account(&self, cx: &mut Context<Self>) -> Div {
        let me = self.store.read(cx).data.me.clone();
        let store = self.store.clone();
        Self::section(
            "Konto",
            vec![
                Self::row("Angemeldet als", div().text_color(c::text()).child(if me.name.is_empty() { "—".to_string() } else { me.name.clone() })),
                Self::row(
                    "MRI",
                    div().font_family(theme::MONO).text_size(px(theme::TEXT_XS)).text_color(c::text_muted()).child(if me.mri.is_empty() { "—".to_string() } else { me.mri.clone() }),
                ),
                Self::row(
                    "",
                    Button::new("sign-out").label("Abmelden").danger().outline().on_click(cx.listener(move |this, _, _, cx| {
                        this.stop_preview();
                        store.read(cx).send(Cmd::SignOut);
                    })),
                ),
            ],
        )
    }

    fn devices_section(&self, cx: &mut Context<Self>) -> Div {
        let loading = self.devices.is_none();
        let (preview_label, busy) = match self.preview {
            Preview::Off => ("Vorschau starten", false),
            Preview::Starting => ("Kamera startet …", true),
            Preview::On(_) => ("Vorschau beenden", false),
        };
        let showing = matches!(self.preview, Preview::On(_));
        let tile = self.tile.clone();
        let mut rows = vec![
            Self::row("Mikrofon", self.dropdown(Kind::Mic, "dd-mic")),
            Self::row("Lautsprecher", div().flex().items_center().gap(px(8.)).child(self.dropdown(Kind::Speaker, "dd-speaker")).child(
                Button::new("test-tone").label("Testton").outline().on_click(cx.listener(|this, _, _, cx| {
                    cx.background_executor().spawn(async { prefs::test_tone() }).detach();
                    this.message = None;
                })),
            ).child(
                Button::new("test-call").label("Testanruf").outline().disabled(busy).on_click(cx.listener(|this, _, _, cx| {
                    this.store.update(cx, |s, _| s.send(crate::engine::Cmd::TestCall));
                })),
            )),
            Self::row("Kamera", self.dropdown(Kind::Camera, "dd-camera")),
            Self::row("Zusätzlicher Klingelton", self.dropdown(Kind::Ringer, "dd-ringer")),
            Self::row(
                "",
                Button::new("preview").label(preview_label).outline().disabled(busy || loading).on_click(cx.listener(|this, _, _, cx| {
                    if matches!(this.preview, Preview::Off) {
                        this.start_preview(cx);
                    } else {
                        this.stop_preview();
                        cx.notify();
                    }
                })),
            ),
        ];
        if showing {
            rows.push(
                div()
                    .ml(px(206.))
                    .w(px(320.))
                    .h(px(180.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(c::border_strong())
                    .overflow_hidden()
                    .child(tile)
                    .into_any_element(),
            );
        }
        if loading {
            rows.push(div().text_size(px(theme::TEXT_XS)).text_color(c::text_faint()).child("Geräte werden gesucht …").into_any_element());
        }
        Self::section("Geräte", rows)
    }

    fn background_section(&self, cx: &mut Context<Self>) -> Div {
        let bg = effects::background(&self.prefs);
        let none = bg == Bg::None;
        let blur = matches!(bg, Bg::Blur { .. });
        let portrait = matches!(bg, Bg::Blur { portrait: true });
        let picture = matches!(bg, Bg::Picture(_));
        let mut rows = vec![Self::row(
            "Hintergrund",
            div()
                .flex()
                .gap(px(6.))
                .child(Self::pick_button("bg-none", "Kein", none).on_click(cx.listener(|this, _, _, cx| this.set_background(Bg::None, cx))))
                .child(Self::pick_button("bg-blur", "Weichzeichnen", blur).on_click(cx.listener(|this, _, _, cx| this.set_background(Bg::Blur { portrait: false }, cx))))
                .child(Self::pick_button("bg-picture", "Bild", picture).on_click(cx.listener(|this, _, _, cx| {
                    match effects::background(&this.prefs) {
                        Bg::Picture(_) => {}
                        _ => this.pick_picture(cx),
                    }
                }))),
        )];
        if blur {
            rows.push(Self::row(
                "Stärke",
                div()
                    .flex()
                    .gap(px(6.))
                    .child(Self::pick_button("blur-standard", "Standard", !portrait).on_click(cx.listener(|this, _, _, cx| this.set_background(Bg::Blur { portrait: false }, cx))))
                    .child(Self::pick_button("blur-portrait", "Porträt", portrait).on_click(cx.listener(|this, _, _, cx| this.set_background(Bg::Blur { portrait: true }, cx)))),
            ));
        }
        if let Bg::Picture(id) = &bg {
            let thumb = effects::thumb_path(id);
            let name = self.picture_name.clone().unwrap_or_else(|| "Eigenes Bild".into());
            rows.push(Self::row(
                "Bild",
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .w(px(140.))
                            .h(px(79.))
                            .flex_none()
                            .rounded(px(4.))
                            .overflow_hidden()
                            .border_1()
                            .border_color(c::border_strong())
                            .bg(c::hover())
                            .when(thumb.exists(), |d| d.child(img(thumb).size_full().object_fit(ObjectFit::Cover))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(6.))
                            .child(div().text_size(px(theme::TEXT_SM)).text_color(c::text()).child(name))
                            .child(
                                Button::new("bg-choose")
                                    .label(if self.picking { "Bild wird geladen …" } else { "Anderes Bild wählen …" })
                                    .outline()
                                    .disabled(self.picking)
                                    .on_click(cx.listener(|this, _, _, cx| this.pick_picture(cx))),
                            ),
                    ),
            ));
        }
        if let Bg::Catalog(id) = &bg {
            rows.push(
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(c::text_faint())
                    .child(format!("Gewählt ist der Teams-Hintergrund „{id}“. Diese Anwendung zeigt ihn nicht an; ein eigenes Bild oder Weichzeichnen ersetzt ihn."))
                    .into_any_element(),
            );
        }
        if self.picking && !picture {
            rows.push(div().text_size(px(theme::TEXT_XS)).text_color(c::text_faint()).child("Bild wird geladen …").into_any_element());
        }
        rows.push(
            div()
                .text_size(px(theme::TEXT_XS))
                .text_color(c::text_faint())
                .child("Der Hintergrund wirkt auf dein Kamerabild in Anrufen und in der Vorschau. Bilder: PNG, JPEG oder BMP, mindestens 360 px je Seite.")
                .into_any_element(),
        );
        Self::section("Hintergrund", rows)
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.last_render = Instant::now();
        let key = matches!(self.preview, Preview::On(_)).then_some("self");
        self.tile.update(cx, |t, _| match key {
            Some(k) => t.set(Some(k), "", ObjectFit::Cover, 16.),
            None => t.release(window),
        });
        // A call took the camera: the preview must not compete with it.
        if self.store.read(cx).data.meeting.is_some() && !matches!(self.preview, Preview::Off) {
            self.stop_preview();
        }
        let message = self.message.clone();
        div()
            .id("settings-view")
            .key_context("Settings")
            .track_focus(&self.focus)
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(c::chrome())
            .child(
                div()
                    .flex_none()
                    .px(px(16.))
                    .h(px(44.))
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(c::border())
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c::text())
                    .child("Einstellungen"),
            )
            .child(
                div()
                    .id("settings-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(760.))
                            .p(px(16.))
                            .flex()
                            .flex_col()
                            .gap(px(14.))
                            .when_some(message, |d, m| {
                                d.child(
                                    div()
                                        .px(px(12.))
                                        .py(px(8.))
                                        .rounded(px(6.))
                                        .bg(c::danger_bg())
                                        .text_color(c::danger())
                                        .text_size(px(theme::TEXT_SM))
                                        .child(m),
                                )
                            })
                            .child(self.account(cx))
                            .child(self.devices_section(cx))
                            .child(self.background_section(cx)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Choice, DEFAULT_LABEL, Kind, choices};
    use crate::engine::prefs::{Devices, Prefs};

    fn devices() -> Devices {
        Devices {
            mics: vec!["A".into(), "B".into()],
            speakers: vec!["S".into()],
            cameras: vec![("/dev/video0".into(), "Cam".into())],
            inactive_outputs: Vec::new(),
        }
    }

    fn prefs(pairs: &[(&str, &str)]) -> Prefs {
        pairs.iter().map(|(k, v)| (k.to_string(), serde_json::Value::String(v.to_string()))).collect()
    }

    #[test]
    fn the_saved_device_is_selected_and_default_comes_first() {
        let (list, at) = choices(Kind::Mic, &devices(), &prefs(&[("micDevice", "B")]));
        assert_eq!(list[0], Choice { label: DEFAULT_LABEL.into(), value: None });
        assert_eq!((at, list[at].value.as_deref()), (2, Some("B")));
        assert_eq!(choices(Kind::Mic, &devices(), &prefs(&[("micDevice", "default")])).1, 0);
        let (cams, at) = choices(Kind::Camera, &devices(), &prefs(&[("cameraDevice", "/dev/video0")]));
        assert_eq!((cams[at].label.as_str(), cams[at].value.as_deref()), ("Cam", Some("/dev/video0")));
    }

    #[test]
    fn an_unplugged_saved_device_stays_visible() {
        let (list, at) = choices(Kind::Speaker, &devices(), &prefs(&[("speakerDevice", "Gone")]));
        assert_eq!((list.len(), at, list[at].value.as_deref()), (3, 2, Some("Gone")));
        assert!(list[at].label.contains("nicht angeschlossen"));
    }
}
