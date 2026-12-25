// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The check a box asks before it lets go of a message (`send_refusal`:
//! `refusal` over `sent_len`) against what each send path measures and
//! refuses (0.6.2): whatever the check allows the path takes, and the
//! other way round, at maxMessageContentSize and around now.

use super::{Compose, clip_message_html, compose_outgoing, refusal, sent_len};
use cxx_qt_lib::QString;
use teams_cli::api;
use teams_cli::api::outbox::MAX_MESSAGE_CONTENT_SIZE as MAX;

const NOW: i64 = 1_900_000_000_000;
const CHAT: &str = "19:0123456789abcdef0123456789abcdef@thread.v2";

fn quote() -> api::messages::Quote {
    api::messages::Quote {
        message_id: "1797900000001".into(),
        sender_mri: "8:orgid:00000000-0000-0000-0000-00000000000a".into(),
        sender_name: "Ay".into(),
        preview: "the message quoted".into(),
    }
}

/// Editor HTML whose Teams form is exactly `len` bytes for `kind` (with
/// `quote` for "rich").
fn body_of(kind: &str, len: usize, quote: Option<&api::messages::Quote>) -> String {
    let empty = sent_len(kind, "", &[], quote, None);
    let pad = |n: usize| "a".repeat(n);
    if kind == "message" {
        return pad(len - empty);
    }
    let base = sent_len(kind, "<p>a</p>", &[], quote, None);
    format!("<p>{}</p>", pad(len - base + 1))
}

/// What send_message's path (send_composed) measures: the text's plain HTML.
fn message_path_len(body: &str) -> usize {
    api::outbox::plain_html(body).len()
}

/// What sendRich's path (send_rich_as, after finish_rich) measures: the
/// outgoing message's content, its quote first.
fn rich_path_len(
    body: &str,
    media: &[api::messages::ComposeMedia],
    q: Option<api::messages::Quote>,
) -> usize {
    let (html, _) = api::messages::teams_html_with_media(body, media);
    let compose = Compose {
        quote: q,
        ..Compose::default()
    };
    compose_outgoing(
        &QString::from("[]"),
        CHAT,
        CHAT.into(),
        html,
        String::new(),
        compose,
    )
    .content
    .len()
}

/// What a reply's, a post's and a chat window's paths measure: the editor
/// HTML in Teams' form.
fn html_path_len(body: &str, media: &[api::messages::ComposeMedia]) -> usize {
    api::messages::teams_html_with_media(body, media).0.len()
}

#[test]
fn the_check_measures_what_each_path_measures() {
    let q = quote();
    for len in [MAX - 1, MAX, MAX + 1] {
        let b = body_of("message", len, None);
        assert_eq!(
            sent_len("message", &b, &[], None, None),
            message_path_len(&b)
        );
        let b = body_of("rich", len, Some(&q));
        assert_eq!(
            sent_len("rich", &b, &[], Some(&q), None),
            rich_path_len(&b, &[], Some(q.clone()))
        );
        let b = body_of("rich", len, None);
        assert_eq!(
            sent_len("rich", &b, &[], None, None),
            rich_path_len(&b, &[], None)
        );
        // (A chat window's message goes as a rich one, its quote with it,
        // 0.6.5.)
        let b = body_of("window", len, Some(&q));
        assert_eq!(
            sent_len("window", &b, &[], Some(&q), None),
            rich_path_len(&b, &[], Some(q.clone()))
        );
        for kind in ["reply", "post", "html"] {
            let b = body_of(kind, len, None);
            // (A reply's and a post's quote isn't in what they measure.)
            assert_eq!(
                sent_len(kind, &b, &[], Some(&q), None),
                html_path_len(&b, &[])
            );
        }
    }
}

#[test]
fn the_check_allows_exactly_what_each_path_takes_at_the_size_limit() {
    let q = quote();
    for kind in ["message", "rich", "reply", "post", "window", "html"] {
        let quote = matches!(kind, "rich" | "window").then_some(&q);
        for (len, goes) in [(MAX - 1, true), (MAX, true), (MAX + 1, false)] {
            let b = body_of(kind, len, quote);
            let checked = refusal(sent_len(kind, &b, &[], quote, None), None, NOW);
            let path = match kind {
                "message" => message_path_len(&b),
                "rich" | "window" => rich_path_len(&b, &[], quote.cloned()),
                _ => html_path_len(&b, &[]),
            };
            assert_eq!(checked.is_none(), goes, "{kind} at {len}");
            assert_eq!(refusal(path, None, NOW), checked, "{kind} at {len}");
        }
    }
}

#[test]
fn a_schedule_now_or_past_is_refused_and_a_later_one_goes() {
    let small = 100;
    assert_eq!(
        refusal(small, Some(NOW), NOW).as_deref(),
        Some("This message was scheduled for a time in the past.")
    );
    assert!(refusal(small, Some(NOW - 1), NOW).is_some());
    assert_eq!(refusal(small, Some(NOW + 1), NOW), None);
    assert_eq!(refusal(small, None, NOW), None);
}

#[test]
fn too_large_says_so_and_a_scheduled_one_says_it_couldnt_be_scheduled() {
    assert_eq!(
        refusal(MAX + 1, None, NOW).as_deref(),
        Some("Message is too large to send.")
    );
    assert_eq!(
        refusal(MAX + 1, Some(NOW + 60_000), NOW).as_deref(),
        Some("Failed to schedule. Message too large.")
    );
}

/// A pasted picture as the box has it, and as it is once uploaded (an id
/// and link as the media store gives them).
fn pasted(uploaded: bool) -> api::messages::ComposeMedia {
    let id = "0-wus-d10-0123456789abcdef0123456789abcdef";
    api::messages::ComposeMedia {
        src: "file:///home/u/.cache/ost/paste/p1.png".into(),
        kind: "pasted".into(),
        title: "image".into(),
        width: 1920,
        height: 1080,
        path: "file:///home/u/.cache/ost/paste/p1.png".into(),
        id: if uploaded { id.into() } else { String::new() },
        url: if uploaded {
            format!("https://us-api.asm.skype.com/v1/objects/{id}/views/imgo")
        } else {
            String::new()
        },
        file_size: if uploaded { 2_345_678 } else { 0 },
        ..Default::default()
    }
}

/// A picture not up yet counts with the longest link it can get: what the
/// check allows still fits once it is uploaded.
#[test]
fn a_picture_not_up_yet_counts_with_room_for_its_link() {
    let body = "<p>see this</p>";
    for kind in ["rich", "reply", "post", "window", "html"] {
        let before = sent_len(kind, body, &[pasted(false)], None, None);
        let after = html_path_len(body, &[pasted(true)]);
        assert!(before >= after, "{kind}: {before} < {after}");
    }
}

/// A stored clip as the recorder gives it.
fn clip() -> serde_json::Value {
    serde_json::json!({
        "id": "0-wus-d10-0123456789abcdef0123456789abcdef",
        "url": "https://us-api.asm.skype.com/v1/objects/0-wus-d10-0123456789abcdef0123456789abcdef/views/video",
        "duration": 12345, "width": 1280, "height": 720
    })
}

/// What a clip's message measures (send_with_clip, a reply's and a post's
/// clip: the clip's card, then the editor HTML in Teams' form), and what
/// the check counts for it: the card's length is the one that goes (its
/// card id is new each time, always 32 digits), so a clip message the
/// check allows is never refused after Send for its size.
#[test]
fn a_clips_card_counts_as_its_message_measures_it() {
    let c = clip();
    for kind in ["html", "reply", "post"] {
        for len in [MAX - 1, MAX, MAX + 1] {
            let card = clip_message_html(&c).unwrap().0.len();
            let b = body_of(kind, len - card, None);
            let path =
                clip_message_html(&c).unwrap().0 + &api::messages::teams_html_with_media(&b, &[]).0;
            let checked = sent_len(kind, &b, &[], None, Some(&c));
            assert_eq!(checked, path.len(), "{kind} at {len}");
            assert_eq!(
                refusal(checked, None, NOW),
                refusal(path.len(), None, NOW),
                "{kind} at {len}"
            );
            assert_eq!(
                refusal(checked, None, NOW).is_none(),
                len <= MAX,
                "{kind} at {len}"
            );
        }
    }
}
