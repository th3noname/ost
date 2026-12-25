// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! `--masked-meeting-test` (test-harness builds only; TASK-0642): a
//! stand-in meeting that hides attendees' names, fed through the backend's
//! own masking (identity_mask) the way a real one is: the call's roster,
//! captions, RTT and transcript, the meeting chat's messages (a quote, a
//! forward, a mention, reactions), members and typing, and photos cached
//! for everyone. HarnessTimers.qml then walks every view of the meeting
//! and fails on any of the hidden people's names, address or photo.
//!
//! Stand-in people only (no account, no network).

use super::*;
use api::messages::{Forwarded, MessageView, Quote, Reaction, Reactor};

/// The meeting's chat.
const THREAD: &str = "19:meeting_ostmaskwalk@thread.v2";
/// Masked by the service (no real name for you).
const HIDDEN: &str = "8:orgid:5e171e15-0000-4000-8000-00000000a11d";
const HIDDEN_NAME: &str = "Zed Sentinelhidden";
const HIDDEN_MAIL: &str = "zed.sentinelhidden@contoso.example";
/// Not in the roster any more (wrote in the chat, spoke in captions).
const GONE: &str = "8:orgid:5e171e15-0000-4000-8000-00000000901e";
const GONE_NAME: &str = "Quill Sentinelgone";
/// A presenter: shown as they are.
const PRESENTER: &str = "8:orgid:5e171e15-0000-4000-8000-0000000f1a77";
const PRESENTER_NAME: &str = "Pat Standin";

/// Set the stand-in meeting up; what the walk must and mustn't find.
pub(super) fn stand_in(mut core: Pin<&mut qobject::Backend>) -> String {
    // A photo for each of them, as if fetched (photo_for's cache), under
    // every name a view may ask with: one must show, the others never. Real
    // files, with the URLs the app makes for a cached picture (avatar_url:
    // the round copy, marked with the write time), so the hidden people's
    // photos could show if the masking let them: without their files the
    // walk would prove nothing about them (and photo_for forgets a picture
    // whose file is gone, TASK-0995).
    let dir = std::env::temp_dir().join(format!("ost-mask-walk-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let urls: Vec<(&str, String)> = ["hidden", "gone", "presenter"]
        .into_iter()
        .map(|who| {
            let jpg = dir.join(format!("user-mask-walk-{who}.jpg"));
            if let Err(e) = std::fs::write(
                &jpg,
                include_bytes!("../../src/calling/testdata/grey16x8.jpg"),
            ) {
                tracing::warn!("masked-meeting-test: no picture file: {e}");
            }
            (who, avatar_url(&jpg))
        })
        .collect();
    let photo = |who: &str| {
        urls.iter()
            .find(|(w, _)| *w == who)
            .map(|(_, u)| u.clone())
            .unwrap_or_default()
    };
    for (id, names, who) in [
        (HIDDEN, [HIDDEN_NAME, "Attendee"], "hidden"),
        (GONE, [GONE_NAME, "Attendee"], "gone"),
        (PRESENTER, [PRESENTER_NAME, PRESENTER_NAME], "presenter"),
    ] {
        for n in names {
            core.as_mut()
                .rust_mut()
                .photos
                .insert(format!("{id}\u{1f}{n}"), Some(photo(who)));
        }
    }
    // The call: a meeting, connected, that hides attendees' names.
    calling::set_call_thread_id(QString::from(THREAD));
    calling::set_call_meeting(true);
    calling::set_call_identities_masked(true);
    calling::set_call_state(QString::from("connected"));
    // The roster as the service sends it (its real names, the worst case),
    // through the call's own roster handling, which republishes it.
    let endpoint = json!({ "ep": { "call": { "mediaStreams": [{ "type": "audio" }] } } });
    let update = json!({ "callAgentPath": "conversation/rosterUpdate/", "body": { "participants": {
        HIDDEN: { "state": "active", "meetingRole": "attendee", "endpoints": endpoint,
                  "details": { "displayName": HIDDEN_NAME, "isIdentityMasked": true } },
        PRESENTER: { "state": "active", "meetingRole": "presenter", "endpoints": endpoint,
                     "details": { "displayName": PRESENTER_NAME } },
    } } });
    if let Some(delta) = teams_cli::calling::roster::roster_delta(&update.to_string()) {
        calling::CALL.with(|o| o.apply_roster(delta));
    }
    let caption = |id: &str, name: &str, text: &str, n: i64| json!({ "id": format!("c{n}"), "kind": "speech", "userId": id, "name": name, "text": text, "isFinal": true, "atMs": n * 1000 });
    calling::set_call_captions_json(QString::from(
        json!([
            caption(HIDDEN, HIDDEN_NAME, "hello from the hidden one", 1),
            caption(
                GONE,
                GONE_NAME,
                &format!("{HIDDEN_NAME}, are you there?"),
                2
            ),
            caption(PRESENTER, PRESENTER_NAME, "welcome", 3),
        ])
        .to_string()
        .as_str(),
    ));
    calling::set_call_transcript_json(QString::from(
        json!([
            caption(HIDDEN, HIDDEN_NAME, "hello from the hidden one", 1),
            caption(GONE, GONE_NAME, "bye", 2),
            caption(PRESENTER, PRESENTER_NAME, "welcome", 3),
        ])
        .to_string()
        .as_str(),
    ));
    calling::set_call_chat_members_json(QString::from(
        json!([
            { "mri": HIDDEN, "name": HIDDEN_NAME, "mail": HIDDEN_MAIL },
            { "mri": PRESENTER, "name": PRESENTER_NAME, "mail": "pat@contoso.example" },
        ])
        .to_string()
        .as_str(),
    ));
    // The meeting chat, open.
    let message = |n: u64, id: &str, name: &str, html: &str| MessageView {
        id: format!("{}", 1_797_000_000_000 + n),
        kind: "RichText/Html".into(),
        sender: name.into(),
        sender_mri: id.into(),
        time: "2026-12-14T05:00:00Z".into(),
        html: html.into(),
        text: html.into(),
        ..Default::default()
    };
    let mut quoted = message(3, PRESENTER, PRESENTER_NAME, "<p>quoting them</p>");
    quoted.quote = Some(Quote {
        message_id: "1797000000001".into(),
        sender_mri: HIDDEN.into(),
        sender_name: HIDDEN_NAME.into(),
        preview: "hello all".into(),
    });
    let mut forwarded = message(4, PRESENTER, PRESENTER_NAME, "<p>see this</p>");
    forwarded.forward = Some(Forwarded {
        sender_mri: GONE.into(),
        sender_name: GONE_NAME.into(),
        html: "<p>forwarded words</p>".into(),
        text: "forwarded words".into(),
        ..Default::default()
    });
    let mut liked = message(1, HIDDEN, HIDDEN_NAME, "<p>hello all</p>");
    liked.reactions = vec![Reaction {
        key: "like".into(),
        emoji: "👍".into(),
        count: 2,
        kinds: 1,
        users: vec![
            Reactor {
                mri: GONE.into(),
                name: GONE_NAME.into(),
                key: "like".into(),
                ..Default::default()
            },
            Reactor {
                mri: PRESENTER.into(),
                name: PRESENTER_NAME.into(),
                key: "like".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    }];
    // A bot's card whose values are sent, never drawn (card_operational):
    // they keep the hidden person as the bot sent them, and nothing drawn
    // or read aloud may show them (Codex); the drawn text is masked.
    let mut card = message(
        6,
        "28:00000000-0000-4000-8000-0000000b0712",
        "Standin Bot",
        "",
    );
    card.kind = "RichText/Media_Card".into();
    card.cards = vec![api::messages::Card {
        content_type: "application/vnd.microsoft.card.adaptive".into(),
        content: json!({ "type": "AdaptiveCard", "version": "1.4", "body": [
            { "type": "TextBlock", "text": format!("Assign this to {HIDDEN_NAME}?") },
            { "type": "Input.ChoiceSet", "id": "who", "style": "expanded", "value": HIDDEN, "choices": [
                { "title": format!("{HIDDEN_NAME}"), "value": HIDDEN },
                { "title": "", "value": HIDDEN_NAME },
                { "title": PRESENTER_NAME, "value": format!("{HIDDEN_MAIL}") } ] },
            { "type": "Input.ChoiceSet", "id": "who2", "style": "compact", "choices": [
                { "title": "", "value": HIDDEN_NAME } ] },
            { "type": "Input.Toggle", "id": "notify", "title": "Notify", "valueOn": HIDDEN_NAME, "valueOff": HIDDEN } ],
            "actions": [{ "type": "Action.Submit", "title": "Assign",
                "data": { "assignee": HIDDEN, "name": HIDDEN_NAME, "mail": HIDDEN_MAIL } }] }),
        ..Default::default()
    }];
    let timeline = vec![
        liked,
        message(2, GONE, GONE_NAME, "<p>I was here</p>"),
        quoted,
        forwarded,
        message(
            5,
            PRESENTER,
            PRESENTER_NAME,
            &format!("<p>thanks <span class=\"mention\">{HIDDEN_NAME}</span></p>"),
        ),
        card,
    ];
    let messages = serde_json::to_string(&timeline).unwrap_or_default();
    let members = json!([
        { "mri": HIDDEN, "name": HIDDEN_NAME, "mail": HIDDEN_MAIL },
        { "mri": GONE, "name": GONE_NAME, "mail": "quill@contoso.example" },
        { "mri": PRESENTER, "name": PRESENTER_NAME, "mail": "pat@contoso.example" },
    ])
    .to_string();
    chat::CHAT.with(|mut c| {
        c.as_mut().set_current_chat_id(QString::from(THREAD));
        c.as_mut()
            .set_current_chat_name(QString::from("Masked meeting walk"));
        c.as_mut().show_messages(&messages);
        c.as_mut().show_chat_members(&members);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(600);
        c.as_mut().rust_mut().typers = vec![Typer {
            key: HIDDEN.to_ascii_lowercase(),
            name: HIDDEN_NAME.into(),
            until,
        }];
        c.as_mut().refresh_typing();
    });
    json!({
        "thread": THREAD,
        "never": [HIDDEN_NAME, GONE_NAME, HIDDEN_MAIL, "quill@contoso.example", "5e171e15-0000-4000-8000-00000000a11d", "5e171e15-0000-4000-8000-00000000901e", photo("hidden"), photo("gone")],
        "always": [PRESENTER_NAME],
        "photo": photo("presenter"),
        "hidden": HIDDEN,
        "presenter": PRESENTER,
    })
    .to_string()
}
