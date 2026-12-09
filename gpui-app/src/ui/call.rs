//! Starting calls and answering them: the chat header's "Anrufen" action
//! and the incoming-call card the workspace overlays.

use gpui_kit::*;

use crate::engine::Cmd;
use crate::model::{CallPhase, IncomingCall};
use crate::store::Store;
use crate::theme::{self, c};
use crate::ui::widgets::avatar;

/// Starts a call in a chat (1:1: rings the other person; group chat: rings
/// the members). Does nothing while a call, a meeting or a ringing call is
/// already shown.
pub fn start_call(store: &Entity<Store>, conv: &str, cx: &mut App) {
    let conv = conv.to_string();
    store.update(cx, |s, _| {
        if s.data.meeting.is_some() {
            return;
        }
        s.send(Cmd::Call { conv });
    });
}

/// The incoming call that rings, if any.
pub fn ringing(store: &Entity<Store>, cx: &App) -> Option<IncomingCall> {
    let m = store.read(cx).data.meeting.as_ref()?;
    (m.phase == CallPhase::Ringing).then(|| m.incoming.clone()).flatten()
}

/// The card for a ringing call: caller, "Annehmen", "Mit Video",
/// "Ablehnen". `None` while nothing rings. Overlay it top right, e.g. as
/// the last child of the workspace's root element.
pub fn incoming_card(store: &Entity<Store>, cx: &App) -> Option<AnyElement> {
    let call = ringing(store, cx)?;
    Some(card(&call, store).absolute().top(px(52.)).right(px(16.)).into_any_element())
}

/// The card itself (positioned by the caller).
pub fn card(call: &IncomingCall, store: &Entity<Store>) -> Stateful<Div> {
    let button = |id: &'static str, label: &'static str, bg: Hsla, fg: Hsla, cmd: Cmd| {
        let store = store.clone();
        div()
            .id(id)
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .py(px(7.))
            .rounded(px(6.))
            .bg(bg)
            .text_color(fg)
            .text_size(px(theme::TEXT_SM))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|s| s.opacity(0.88))
            .on_click(move |_, _, cx| {
                let cmd = cmd.clone();
                store.update(cx, |s, cx| {
                    s.send(cmd);
                    // The card goes at once; the engine's next meeting event
                    // (connecting, or none after Ablehnen) replaces this.
                    if s.data.meeting.as_ref().is_some_and(|m| m.phase == CallPhase::Ringing) {
                        s.data.meeting = None;
                    }
                    cx.notify();
                });
            })
            .child(label)
    };
    let what = match (call.group.is_some(), call.video) {
        (true, true) => "Eingehender Gruppen-Videoanruf",
        (true, false) => "Eingehender Gruppenanruf",
        (false, true) => "Eingehender Videoanruf",
        (false, false) => "Eingehender Anruf",
    };
    div()
        .id("incoming-call")
        .w(px(340.))
        .p(px(14.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .rounded(px(10.))
        .bg(c::surface())
        .border_1()
        .border_color(c::border_strong())
        .shadow_lg()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(avatar(&call.caller, 40., false))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(div().text_size(px(theme::TEXT_SM)).text_color(c::live()).font_weight(FontWeight::SEMIBOLD).child(what))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c::text())
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(call.caller.clone()),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .child(button("ring-accept", "Annehmen", c::ok(), c::on_accent(), Cmd::Answer { video: false }))
                .child(button("ring-video", "Mit Video", c::accent(), c::on_accent(), Cmd::Answer { video: true }))
                .child(button("ring-decline", "Ablehnen", c::danger(), rgb(0xFFFFFF).into(), Cmd::Decline)),
        )
}
