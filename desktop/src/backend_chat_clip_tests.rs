// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A new chat's first message whose clip is stored after you've moved on
//! (TASK-0953) goes with the quote, delivery option and schedule its own
//! box had set when you left it, as FirstMessageClip.qml holds them and
//! hands them to send_with_clip_to ({quote, importance, scheduleAt}), as
//! its box's Send would take them; nothing of the open chat's box.

use super::{compose_outgoing, options_compose};
use cxx_qt_lib::QString;
use serde_json::json;

const A: &str = "19:first-clip-a@thread.v2";

/// What goes to A with `options`, built as send_with_clip_to builds it
/// (send_composed: the schedule is taken off for Teams' scheduled send).
fn sent_to_a(options: serde_json::Value) -> (teams_cli::api::outbox::Outgoing, Option<i64>) {
    let mut compose = options_compose(&options);
    compose.ams_refs = vec!["clip-1".into()];
    let schedule = compose.schedule_ms.take();
    let o = compose_outgoing(
        &QString::from("[]"),
        A,
        A.into(),
        "<p>hi A</p>".into(),
        String::new(),
        compose,
    );
    (o, schedule)
}

/// The quote as the box holds it (root.quoting, setReplyQuote's form).
fn a_quote() -> serde_json::Value {
    json!({
        "message_id": "1797900000001",
        "sender_mri": "8:orgid:aaaa",
        "sender_name": "Ay",
        "preview": "for A"
    })
}

#[test]
fn a_held_first_message_goes_with_its_own_quote() {
    let (o, schedule) = sent_to_a(json!({ "quote": a_quote(), "importance": "", "scheduleAt": 0 }));
    assert_eq!(o.conversation_id, A);
    assert_eq!(o.quote.as_ref().map(|q| q.preview.as_str()), Some("for A"));
    assert!(o.content.contains("1797900000001"), "{}", o.content);
    assert!(o.importance.is_empty() && schedule.is_none());
    assert_eq!(o.ams_references, vec!["clip-1".to_string()]);
}

#[test]
fn a_held_first_message_goes_urgent_as_its_box_was() {
    let (o, schedule) =
        sent_to_a(json!({ "quote": null, "importance": "urgent", "scheduleAt": 0 }));
    assert_eq!(o.importance, "urgent");
    assert!(o.quote.is_none() && schedule.is_none());
    // Only Teams' delivery options.
    let (o, _) = sent_to_a(json!({ "importance": "loud" }));
    assert!(o.importance.is_empty());
}

#[test]
fn a_held_first_message_is_scheduled_as_its_box_was() {
    // (The box's scheduleAt is a JS number of milliseconds.)
    let (o, schedule) =
        sent_to_a(json!({ "quote": null, "importance": "", "scheduleAt": 1_900_000_000_000.0 }));
    // Scheduled for then, not sent now.
    assert_eq!(schedule, Some(1_900_000_000_000));
    assert!(o.quote.is_none() && o.importance.is_empty());
}

#[test]
fn a_held_first_message_with_nothing_set_takes_nothing() {
    let (o, schedule) = sent_to_a(json!({}));
    assert!(o.quote.is_none() && o.importance.is_empty() && schedule.is_none());
    let (o, schedule) = sent_to_a(json!({ "quote": null, "importance": "", "scheduleAt": 0 }));
    assert!(o.quote.is_none() && o.importance.is_empty() && schedule.is_none());
}

/// On main (TASK-0642) a quote a box hands back is never sent as its view
/// shows it: a held first message's quote, and the quote Send's check
/// measures, are rebuilt from the stored message by its id
/// (quote_from_view), as every other send path's.
#[test]
fn a_held_first_messages_quote_is_rebuilt_from_the_stored_message() {
    let src = include_str!("backend_chat.rs");
    let at = src.find("    pub fn send_with_clip_to(").unwrap();
    let body = &src[at..];
    let body = &body[..body.find("\n    }\n").unwrap()];
    assert!(body.contains("compose.quote = (!options[\"quote\"].is_null())"));
    assert!(body.contains("self.quote_from_view("));
    let at = src.find("    pub fn send_refusal(").unwrap();
    let body = &src[at..];
    let body = &body[..body.find("\n    }\n").unwrap()];
    assert!(
        body.contains("self.quote_from_view(&self.rust().current_chat_id.to_string(), quote_json)")
    );
    // The main box's quote at Send, too: by quote_from_view, which keeps a
    // quote whose message isn't loaded (a draft's, after a restart), not by
    // the id alone (set_reply_quote finds only loaded messages).
    let at = src.find("    pub fn set_reply_quote_from_box(").unwrap();
    let body = &src[at..];
    let body = &body[..body.find("\n    }\n").unwrap()];
    assert!(
        body.contains("self.quote_from_view(&self.rust().current_chat_id.to_string(), quote_json)")
    );
    let send = include_str!("../qml/ComposeSend.qml");
    assert!(
        send.contains("c.setReplyQuoteFromBox(box.quoting ? JSON.stringify(box.quoting) : \"\")")
    );
    assert!(!send.contains("setReplyQuote("));
}
