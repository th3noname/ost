//! Sign-in screen: shown over the workspace while no account is signed in.
//!
//! Device-code sign-in (the engine's `Cmd::SignIn`): when the code arrives
//! it is copied to the clipboard and the browser opens Microsoft's page
//! once; the engine notices the approval by itself.

use gpui_kit::component::{Sizable, spinner::Spinner};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::engine::Cmd;
use crate::model::Session;
use crate::store::Store;
use crate::theme::{self, c};
use crate::ui::widgets;

pub struct LoginView {
    store: Entity<Store>,
    /// The device code we already copied and opened the browser for.
    opened: Option<String>,
    /// Waiting for the engine's answer to "Anmelden".
    starting: bool,
}

/// Whether the sign-in screen covers the workspace.
pub fn needed(s: &Session) -> bool {
    matches!(s, Session::SignedOut | Session::DeviceCode { .. } | Session::Error(_))
}

impl LoginView {
    pub fn new(store: Entity<Store>, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |this, store, cx| {
            let session = store.read(cx).data.session.clone();
            if !matches!(session, Session::SignedOut) {
                this.starting = false;
            }
            if let Session::DeviceCode { code, url } = &session
                && this.opened.as_deref() != Some(code)
            {
                this.opened = Some(code.clone());
                // (not in the demo's sign-in preview: no browser for a fake code)
                if std::env::var_os("OST_DEMO_LOGIN").is_none() {
                    cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                    cx.open_url(url);
                }
            }
            cx.notify();
        })
        .detach();
        Self { store, opened: None, starting: false }
    }

    fn sign_in(&mut self, cx: &mut Context<Self>) {
        self.starting = true;
        self.opened = None;
        self.store.update(cx, |s, _| s.send(Cmd::SignIn));
        cx.notify();
    }
}

fn button(id: &'static str, label: &'static str, primary: bool) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(14.))
        .py(px(7.))
        .rounded(px(6.))
        .cursor_pointer()
        .font_weight(FontWeight::MEDIUM)
        .map(|d| {
            if primary {
                d.bg(c::accent()).text_color(c::on_accent())
            } else {
                d.border_1().border_color(c::border_strong()).text_color(c::text()).hover(|s| s.bg(c::hover()))
            }
        })
        .child(label)
}

impl Render for LoginView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.store.read(cx).data.session.clone();
        let muted = |t: String| div().text_color(c::text_muted()).child(t);

        let body = match session {
            Session::DeviceCode { code, url } => {
                let (c2, u2) = (code.clone(), url.clone());
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(muted(
                        "Der Code ist in der Zwischenablage, und der Browser ist geöffnet. Füge ihn dort ein und melde dich an."
                            .into(),
                    ))
                    .child(
                        div()
                            .py(px(14.))
                            .flex()
                            .justify_center()
                            .rounded(px(8.))
                            .bg(c::surface())
                            .border_1()
                            .border_color(c::border())
                            .font_family(theme::MONO)
                            .text_size(px(28.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(code),
                    )
                    .child(div().text_size(px(theme::TEXT_SM)).text_color(c::text_faint()).child(url))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(button("login-again", "Erneut kopieren und öffnen", false).on_click(
                                move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(c2.clone()));
                                    cx.open_url(&u2);
                                },
                            ))
                            .child(div().ml_auto().flex().items_center().gap(px(6.)).text_color(c::text_muted()).child(
                                Spinner::new().small().color(c::text_faint()),
                            ).child("Warte auf Bestätigung …")),
                    )
            }
            Session::Error(e) => div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(div().px(px(10.)).py(px(8.)).rounded(px(6.)).bg(c::danger_bg()).text_color(c::text()).child(e))
                .child(
                    div().flex().child(
                        button("login-retry", "Erneut anmelden", true)
                            .on_click(cx.listener(|this, _, _, cx| this.sign_in(cx))),
                    ),
                ),
            _ => div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(muted(
                    "Melde dich mit deinem Microsoft-Konto an. Du bekommst einen Code, den du im Browser bestätigst. Die Anmeldung bleibt danach erhalten."
                        .into(),
                ))
                .child(div().flex().items_center().gap(px(10.)).map(|d| {
                    if self.starting {
                        d.child(Spinner::new().small().color(c::text_faint())).child(muted("Anmeldung wird gestartet …".into()))
                    } else {
                        d.child(button("login-start", "Anmelden", true).on_click(cx.listener(|this, _, _, cx| this.sign_in(cx))))
                    }
                })),
        };

        div()
            .id("login")
            .absolute()
            .inset_0()
            // Below the title bar: the window stays movable and closable.
            .top(px(theme::TITLE_BAR_H))
            .flex()
            .items_center()
            .justify_center()
            .bg(c::bg())
            .occlude()
            .child(
                div()
                    .w(px(440.))
                    .p(px(24.))
                    .flex()
                    .flex_col()
                    .gap(px(18.))
                    .rounded(px(10.))
                    .bg(c::chrome())
                    .border_1()
                    .border_color(c::border())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(widgets::dot(c::accent(), 10.))
                            .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child("Bei Teams anmelden")),
                    )
                    .child(body),
            )
    }
}
