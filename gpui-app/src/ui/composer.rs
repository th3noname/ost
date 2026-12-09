//! The Markdown composer: a bordered multi-line input in the mono font
//! with a footer of hints, optional preview, and per-conversation drafts.

use std::collections::HashMap;

use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::*;

use crate::model::ConvId;
use crate::store::Store;
use crate::theme::{self, c};

/// Unsent text per conversation (and thread), kept while the app runs.
#[derive(Default)]
struct Drafts(HashMap<String, String>);
impl Global for Drafts {}

fn draft_key(conv: &str, reply_to: &Option<String>) -> String {
    match reply_to {
        Some(r) => format!("{conv}\u{1}{r}"),
        None => conv.to_string(),
    }
}

/// Nothing but white space, no-break spaces and zero-width characters.
fn is_blank(s: &str) -> bool {
    s.chars().all(|c| c.is_whitespace() || c.is_control() || matches!(c, '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}'))
}

pub enum ComposerEvent {
    /// A message was handed to the store.
    Sent,
}

pub struct Composer {
    conv: ConvId,
    reply_to: Option<String>,
    store: Entity<Store>,
    input: Entity<TextareaState>,
    preview: bool,
    _sub: Subscription,
}

impl EventEmitter<ComposerEvent> for Composer {}

impl Composer {
    pub fn new(
        conv: ConvId,
        reply_to: Option<String>,
        target_name: &str,
        store: Entity<Store>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = if reply_to.is_some() {
            "Antworten …".to_string()
        } else {
            format!("Nachricht an {target_name}")
        };
        let input = cx.new(|cx| {
            TextareaState::new(window, cx).auto_grow(1, 8).submit_on_enter(true).placeholder(placeholder)
        });
        let key = draft_key(&conv, &reply_to);
        if let Some(text) = cx.try_global::<Drafts>().and_then(|d| d.0.get(&key).cloned()) {
            input.update(cx, |s, cx| s.set_value(text, window, cx));
        }
        let sub = cx.subscribe_in(&input, window, |this, input, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => {
                let text = input.read(cx).value().to_string();
                let key = draft_key(&this.conv, &this.reply_to);
                let drafts = cx.default_global::<Drafts>();
                if text.is_empty() {
                    drafts.0.remove(&key);
                } else {
                    drafts.0.insert(key, text);
                }
                if this.preview {
                    cx.notify();
                }
            }
            InputEvent::PressEnter { shift: false, .. } => this.submit(window, cx),
            _ => {}
        });
        Self { conv, reply_to, store, input, preview: false, _sub: sub }
    }

    /// Updates the placeholder once the conversation's name is known.
    pub fn set_target(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.reply_to.is_none() {
            let p = format!("Nachricht an {name}");
            self.input.update(cx, |s, cx| s.set_placeholder(p, window, cx));
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |s, cx| s.focus(window, cx));
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let md = self.input.read(cx).value().to_string();
        if is_blank(&md) {
            if !md.is_empty() {
                self.input.update(cx, |s, cx| s.clean(window, cx));
            }
            return;
        }
        let html = crate::markdown::to_teams_html(&md);
        // Markdown that renders to nothing (e.g. only an empty comment).
        if crate::html::plain_text(&html).trim().is_empty() && !html.contains("<img") {
            return;
        }
        let (conv, reply_to) = (self.conv.clone(), self.reply_to.clone());
        self.store.update(cx, |s, cx| s.send_message(conv, html, md, reply_to, cx));
        self.input.update(cx, |s, cx| s.clean(window, cx));
        cx.default_global::<Drafts>().0.remove(&draft_key(&self.conv, &self.reply_to));
        self.preview = false;
        cx.emit(ComposerEvent::Sent);
        cx.notify();
    }

    fn on_key(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        if k.modifiers.control && k.modifiers.shift && k.key == "p" {
            self.preview = !self.preview;
            cx.stop_propagation();
            cx.notify();
        } else if k.key == "escape" && self.preview {
            self.preview = false;
            cx.stop_propagation();
            cx.notify();
        }
    }
}

impl Render for Composer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let preview = if self.preview {
            let md = self.input.read(cx).value().to_string();
            let body: AnyElement = if is_blank(&md) {
                div().text_color(c::text_faint()).child("Nichts zur Vorschau").into_any_element()
            } else {
                crate::html::render(&crate::markdown::to_teams_html(&md), cx)
            };
            Some(
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(c::border())
                    .max_h(px(240.))
                    .overflow_hidden()
                    .child(
                        div()
                            .mb(px(4.))
                            .text_size(px(theme::TEXT_XS))
                            .text_color(c::text_faint())
                            .child("Vorschau"),
                    )
                    .child(body),
            )
        } else {
            None
        };
        div()
            .id("composer")
            .flex_none()
            .mx(px(16.))
            .mb(px(14.))
            .border_1()
            .border_color(c::border_strong())
            .rounded(px(8.))
            .bg(c::composer())
            .on_key_down(cx.listener(Self::on_key))
            .children(preview)
            .child(
                div().px(px(6.)).py(px(4.)).font_family(theme::MONO).text_size(px(theme::TEXT_SM)).child(
                    Textarea::new(&self.input).appearance(false).bordered(false),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .px(px(10.))
                    .py(px(6.))
                    .border_t_1()
                    .border_color(c::border())
                    .text_size(px(theme::TEXT_XS))
                    .text_color(c::text_faint())
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(div().flex_none().font_family(theme::MONO).child("Markdown"))
                    .child(div().min_w_0().truncate().child("Ctrl Shift P Vorschau"))
                    .child(div().flex_none().ml_auto().child("Enter senden · Shift Enter Zeile")),
            )
    }
}
