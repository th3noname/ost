// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! What each send path takes of what the box shows (0.6.5): a chat's own
//! window, a box with files, an app's card alone. Whatever the box shows
//! either goes with the message, or Send says why not and the box keeps it
//! (the QML side: desktop/tests/tst_compose_send.qml).

use super::ChatRust;
use teams_cli::api;

const CHAT: &str = "19:0123456789abcdef0123456789abcdef@thread.v2";
const OTHER: &str = "19:fedcba9876543210fedcba9876543210@thread.v2";
const PIC: &str = "0-wus-d10-0123456789abcdef0123456789abcdef";

fn quote() -> api::messages::Quote {
    api::messages::Quote {
        message_id: "1797900000001".into(),
        sender_mri: "8:orgid:00000000-0000-0000-0000-00000000000a".into(),
        sender_name: "Ay".into(),
        preview: "the question".into(),
    }
}

/// A pasted picture as the box has it, and as it is once uploaded.
fn pasted(uploaded: bool) -> api::messages::ComposeMedia {
    api::messages::ComposeMedia {
        src: "file:///home/u/.cache/ost/paste/p1.png".into(),
        kind: "pasted".into(),
        title: "image".into(),
        width: 640,
        height: 480,
        path: "file:///home/u/.cache/ost/paste/p1.png".into(),
        id: if uploaded { PIC.into() } else { String::new() },
        url: if uploaded {
            format!("https://us-api.asm.skype.com/v1/objects/{PIC}/views/imgo")
        } else {
            String::new()
        },
        file_size: if uploaded { 23_456 } else { 0 },
        ..Default::default()
    }
}
const BOX_HTML: &str =
    "<p>see <img src=\"file:///home/u/.cache/ost/paste/p1.png\" width=\"640\" height=\"480\"></p>";

/// The body of `name` in backend_chat.rs (a method or a free function).
fn body_of(name: &str) -> String {
    let src = include_str!("backend_chat.rs");
    // (A generic one's name is followed by `<`: upload_compose_pictures_or.)
    let at = [
        "    pub fn ",
        "    pub(super) fn ",
        "    fn ",
        "pub(super) fn ",
    ]
    .iter()
    .flat_map(|p| ["(", "<"].map(|after| format!("{p}{name}{after}")))
    .find_map(|p| src.find(p.as_str()))
    .unwrap_or_else(|| panic!("no fn {name} in backend_chat.rs"));
    let b = &src[at..];
    let end = b
        .find("\n    }\n")
        .into_iter()
        .chain(b.find("\n}\n"))
        .min()
        .unwrap();
    b[..end].to_string()
}

/// A chat window's message that couldn't go is offered to the boxes first,
/// whatever the main window shows: the window's box takes it; only if none
/// does is it its chat's kept draft.
#[test]
fn a_chat_windows_message_that_couldnt_go_goes_back_to_its_window() {
    assert!(super::offered_to_boxes(true, false));
    assert!(super::offered_to_boxes(false, true));
    assert!(!super::offered_to_boxes(false, false));
    let b = body_of("rich_failed");
    assert!(b.contains("let window = send.window;"), "{b}");
    let offer = b.find("if offered_to_boxes(back.open, window) {").unwrap();
    let hand = b.find(".hand_back(&back.chat").unwrap();
    let draft = b.find("drafts.insert(back.chat.clone(), draft);").unwrap();
    assert!(offer < hand && hand < draft);
}

/// A message with files whose pictures upload while the sign-in changes
/// goes nowhere under the other account: each files way checks the
/// session at Send before it sends, and again when the upload comes back
/// (it calls itself with the session at Send).
#[test]
fn files_sent_before_a_sign_in_change_go_nowhere() {
    let now = teams_cli::auth::session();
    assert!(!super::session_changed(now, &[]));
    assert!(super::session_changed(now.wrapping_add(1), &[pasted(true)]));
    for name in ["send_chat_files_html_as", "send_thread_files_html_as"] {
        let b = body_of(name);
        let check = b.find("if session_changed(session, ").unwrap_or(usize::MAX);
        assert!(
            check < b.find("upload_compose_pictures_or(").unwrap(),
            "{name}"
        );
        assert!(check < b.find("self.send_files_in(").unwrap(), "{name}");
        // (The upload's continuation keeps the session at Send.)
        assert!(b.contains("session,\n"), "{name}");
        assert!(!b.contains("session: teams_cli::auth::session()"), "{name}");
    }
    for caller in [
        "send_files_html",
        "send_chat_window_files_html",
        "send_thread_files_html",
    ] {
        assert!(
            body_of(caller).contains("teams_cli::auth::session(),"),
            "{caller}"
        );
    }
}

/// A thread reply with files whose pictures can't upload is back in its
/// box (or its post's draft) with its files, as a chat's is.
#[test]
fn a_reply_with_files_whose_pictures_cant_upload_comes_back() {
    let b = body_of("send_thread_files_html_as");
    assert!(b.contains("upload_compose_pictures_or("), "{b}");
    assert!(
        b.contains("pictures_failed_files_draft(&paths, &text, &importance)"),
        "{b}"
    );
    assert!(b.contains("chat: thread,"), "{b}");
}

/// A recorded clip's reply takes an app's own card set for it, as the
/// main window's clip message does.
#[test]
fn a_clips_reply_takes_its_apps_card() {
    let b = body_of("send_thread_clip");
    assert!(
        b.contains("app_card: self.as_mut().rust_mut().next_app_card.take(),"),
        "{b}"
    );
}

/// The bug a chat window had (F9): its message's HTML made straight from
/// the box, the pasted picture not uploaded, goes as an empty picture.
#[test]
fn a_pasted_picture_not_uploaded_goes_as_an_empty_picture() {
    let (html, _) = api::messages::teams_html_with_media(BOX_HTML, &[pasted(false)]);
    assert!(html.contains("<img src=\"\""), "{html}");
    let (html, _) = api::messages::teams_html_with_media(BOX_HTML, &[pasted(true)]);
    assert!(!html.contains("src=\"\""), "{html}");
    assert!(html.contains(&format!("itemid=\"{PIC}\"")), "{html}");
}

/// A chat window's message goes as the main window's rich message: what
/// its box set is taken at Send (none left for another send), its
/// pictures uploaded first (send_rich_as), then sent to the window's chat
/// whatever the main window shows, with its quote and delivery option.
#[test]
fn a_chat_windows_message_goes_with_its_pictures_uploaded() {
    let mut chat = ChatRust::showing_for_tests(OTHER);
    chat.next_importance = "urgent".into();
    chat.next_app_card = Some(api::link_unfurl::AppCard {
        url: "https://example.com/card".into(),
        app_id: "app-1".into(),
        ..Default::default()
    });
    let send = chat.window_send(
        CHAT.into(),
        BOX_HTML.into(),
        vec![serde_json::to_value(pasted(false)).unwrap()],
        Some(quote()),
    );
    assert!(send.window);
    assert_eq!(send.chat, CHAT);
    assert!(chat.next_importance.is_empty() && chat.next_app_card.is_none());
    // (The upload's references, set for this message.)
    chat.next_ams_refs = vec![PIC.into()];
    let (o, schedule) = chat.finish_rich(send, &[pasted(true)]).expect("it goes");
    assert_eq!(schedule, None);
    assert_eq!(o.conversation_id, CHAT);
    assert_eq!(o.importance, "urgent");
    assert_eq!(
        o.quote.as_ref().map(|q| q.message_id.as_str()),
        Some("1797900000001")
    );
    assert!(
        o.content.contains(&format!("itemid=\"{PIC}\"")),
        "{}",
        o.content
    );
    assert!(!o.content.contains("src=\"\""), "{}", o.content);
    assert_eq!(o.ams_references, vec![PIC.to_string()]);
    assert!(o.app_card.is_some());
}

/// The window's send is the rich message's: through send_rich_as, which
/// uploads the pictures before anything goes.
#[test]
fn a_chat_windows_message_is_sent_through_the_picture_upload() {
    let src = include_str!("backend_chat.rs");
    let body = |name: &str| {
        let at = src
            .find(&format!("    pub fn {name}("))
            .or_else(|| src.find(&format!("    pub(super) fn {name}(")))
            .unwrap();
        let b = &src[at..];
        b[..b.find("\n    }\n").unwrap()].to_string()
    };
    let w = body("send_chat_window_message");
    assert!(w.contains(".window_send("), "{w}");
    assert!(w.contains("self.send_rich_as(send, media);"), "{w}");
    assert!(!w.contains("teams_html_with_media"), "{w}");
    assert!(!w.contains("submit_outgoing"), "{w}");
    let r = body("send_rich_as");
    let up = r.find("upload_compose_pictures_or(").unwrap();
    assert!(up < r.find("finish_rich(").unwrap());
}

/// A chat's message with files and its box's HTML (the main window's
/// filesHtml path, a chat window's files with more than plain text): its
/// pictures upload first, as a thread reply's do, and it goes to the chat
/// it was sent in; pictures that can't upload send nothing, and the
/// message is back in its box with its files (F2, F3).
#[test]
fn files_with_the_boxs_html_upload_its_pictures_first() {
    let src = include_str!("backend_chat.rs");
    let body = |name: &str| {
        let at = src
            .find(&format!("    pub fn {name}("))
            .or_else(|| src.find(&format!("    pub(super) fn {name}(")))
            .unwrap();
        let b = &src[at..];
        b[..b.find("\n    }\n").unwrap()].to_string()
    };
    for caller in ["send_files_html", "send_chat_window_files_html"] {
        let b = body(caller);
        assert!(b.contains("self.send_chat_files_html_as("), "{caller}");
        assert!(b.contains("media,"), "{caller}: its pictures");
        assert!(b.contains("quote"), "{caller}: its quote");
        assert!(b.contains("importance"), "{caller}");
    }
    let f = body("send_chat_files_html_as");
    let up = f.find("upload_compose_pictures_or(").unwrap();
    let send = f.find("self.send_files_in(").unwrap();
    assert!(up < send);
    // (The upload's answer decides: while its pictures upload, the message
    // waits for them; it isn't sent at once beside the upload too.)
    let gate = f
        .find("        if self.as_mut().upload_compose_pictures_or(")
        .expect("the upload's answer is the whole condition");
    assert!(
        f[gate..send].contains(") {\n            return;\n        }"),
        "{}",
        &f[gate..send]
    );
    assert!(f.contains("pictures_failed_files_draft(&paths, &text, &importance)"));
    assert!(f.contains("give_back_to(RichBack {"));
    // (The files message carries its pictures in its HTML.)
    assert!(f.contains("Some(text),"));
}

/// What goes back to the box when the pictures can't upload: all of it.
#[test]
fn files_whose_pictures_cant_upload_come_back_whole() {
    let text = super::FilesText {
        html: BOX_HTML.into(),
        media: vec![pasted(false)],
        quote: Some(quote()),
    };
    let d =
        super::pictures_failed_files_draft("/tmp/a.txt\n cloud:{\"id\":\"x\"}\n\n", &text, "high");
    assert_eq!(
        d["files"],
        serde_json::json!(["/tmp/a.txt", "cloud:{\"id\":\"x\"}"])
    );
    assert_eq!(d["html"], BOX_HTML);
    assert_eq!(d["media"][0]["kind"], "pasted");
    assert_eq!(d["quote"]["message_id"], "1797900000001");
    assert_eq!(d["importance"], "high");
}

/// The files message's HTML with its uploaded pictures: Teams' picture,
/// not an empty one, and the quote first.
#[test]
fn a_files_messages_html_carries_its_uploaded_pictures() {
    let (html, _) = api::messages::teams_html_with_media(BOX_HTML, &[pasted(true)]);
    assert!(html.contains(&format!("itemid=\"{PIC}\"")), "{html}");
    assert!(!html.contains("file:///"), "{html}");
}

/// The plain-text files send keeps a quote set for it, before its text.
#[test]
fn the_plain_files_send_keeps_its_quote() {
    let src = include_str!("backend_chat.rs");
    let at = src.find("    pub fn send_files(").unwrap();
    let b = &src[at..];
    let b = &b[..b.find("\n    }\n").unwrap()];
    assert!(!b.contains("_quote"), "{b}");
    assert!(b.contains("quote: Some(q),"), "{b}");
    assert_eq!(super::plain_files_html("  "), "");
    let html = super::plain_files_html("hello <b>");
    let (sent, _) = api::messages::teams_html_with_media(&html, &[]);
    assert!(sent.contains("hello") && !sent.contains("<b>"), "{sent}");
}

/// An app's card with no text goes (F1): the main window's rich message
/// and a chat window's both end in finish_rich, which sent nothing for it,
/// and the box had already cleared. With nothing at all, nothing goes.
#[test]
fn an_apps_card_with_no_text_goes() {
    let card = || api::link_unfurl::AppCard {
        url: "https://example.com/poll".into(),
        app_id: "app-polls".into(),
        ..Default::default()
    };
    let mut chat = ChatRust::showing_for_tests(CHAT);
    chat.next_app_card = Some(card());
    let send = chat.rich_send(String::new(), Vec::new()).unwrap();
    let (o, _) = chat.finish_rich(send, &[]).expect("the card goes");
    assert_eq!(o.conversation_id, CHAT);
    assert_eq!(
        o.app_card.as_ref().map(|(c, _)| c.app_id.as_str()),
        Some("app-polls")
    );
    // A chat window's.
    chat.next_app_card = Some(card());
    let send = chat.window_send(OTHER.into(), String::new(), Vec::new(), None);
    let (o, _) = chat.finish_rich(send, &[]).expect("the window's card goes");
    assert_eq!(o.conversation_id, OTHER);
    assert!(o.app_card.is_some());
    // Nothing: nothing goes.
    let send = chat.rich_send("  ".into(), Vec::new()).unwrap();
    assert!(chat.finish_rich(send, &[]).is_none());
}

/// A recorded clip as the box has it once stored.
fn clip() -> serde_json::Value {
    serde_json::json!({
        "id": "0-wus-d10-c11pc11pc11pc11pc11pc11pc11pc11p",
        "url": "https://us-api.asm.skype.com/v1/objects/0-wus-d10-c11pc11pc11pc11pc11pc11pc11pc11p/views/video",
        "duration": 12345, "width": 1280, "height": 720,
        "path": "/home/u/.cache/ost/recordings/clip-1.mp4"
    })
}

/// The bug a clip message had (F8): its HTML made straight from the box,
/// a pasted picture beside the clip goes as an empty picture.
#[test]
fn a_clips_pasted_picture_not_uploaded_goes_empty() {
    let (html, _, _) = super::clip_send_html(&clip(), BOX_HTML, &[pasted(false)]).unwrap();
    assert!(html.contains("<img src=\"\""), "{html}");
    let (html, _, id) = super::clip_send_html(&clip(), BOX_HTML, &[pasted(true)]).unwrap();
    assert!(!html.contains("src=\"\""), "{html}");
    assert!(html.contains(&format!("itemid=\"{PIC}\"")), "{html}");
    // Its references: the recording, then the picture.
    assert_eq!(
        super::clip_ams_refs(id.clone(), &[pasted(true)]),
        vec![id.clone(), PIC.to_string()]
    );
    assert_eq!(super::clip_ams_refs(id.clone(), &[]), vec![id]);
    assert!(super::pictures_to_upload(&[pasted(false)]));
    assert!(!super::pictures_to_upload(&[pasted(true)]));
}

/// A clip message uploads its pictures before it's made (send_clip), and
/// one that can't go is back in its chat's box with its clip.
#[test]
fn a_clip_message_uploads_its_pictures_first_and_comes_back_whole() {
    let src = include_str!("backend_chat.rs");
    let at = src.find("    fn send_clip(").unwrap();
    let b = &src[at..];
    let b = &b[..b.find("\n    }\n").unwrap()];
    let up = b.find("upload_compose_pictures_or(").unwrap();
    assert!(up < b.find("clip_send_html(&clip").unwrap());
    // (Pictures to upload, or one the box shows that wouldn't go, are the
    // whole condition, and the clip waits for them: no send of its own
    // beside the upload's.)
    let gate = b
        .find(
            "        if pictures_to_upload(&media) || api::messages::lost_pictures(&checked, &media) > 0 {\n",
        )
        .expect("pictures to upload or a lost one decide the upload step");
    assert!(gate < up);
    let ret = "return self.as_mut().";
    assert_eq!(b[..up].rfind(ret), Some(up - ret.len()), "{b}");
    assert_eq!(b.matches("give_back_to(back)").count(), 2, "{b}");
    assert!(b.contains("compose.ams_refs = clip_ams_refs(id, &media);"));
    let compose = super::Compose {
        quote: Some(quote()),
        importance: "high".into(),
        schedule_ms: Some(1_900_000_000_000),
        ..Default::default()
    };
    let media = serde_json::to_string(&[pasted(false)]).unwrap();
    let back = super::clip_back(CHAT, &clip(), BOX_HTML, &media, &compose);
    assert_eq!(back.chat, CHAT);
    assert_eq!(back.clip, clip());
    assert_eq!(
        back.clip_files,
        vec!["/home/u/.cache/ost/recordings/clip-1.mp4".to_string()]
    );
    assert_eq!(back.draft["html"], BOX_HTML);
    assert_eq!(back.draft["media"][0]["kind"], "pasted");
    assert_eq!(back.draft["quote"]["message_id"], "1797900000001");
    assert_eq!(back.draft["importance"], "high");
    assert_eq!(back.draft["scheduleAt"], 1_900_000_000_000_i64);
    // (Without a Loop component: its text as it was, no link added.)
    assert!(!back.loop_as_link);
}

/// A clip message with a Loop component that couldn't go (its pictures
/// didn't upload, or it was refused once they had: both of send_clip's
/// give-backs) comes back with the component's link after its text, as a
/// rich message does, never without it (Codex on #939).
#[test]
fn a_clip_message_that_comes_back_keeps_its_loop_components_link() {
    let src = include_str!("backend_chat.rs");
    let at = src.find("    fn send_clip(").unwrap();
    let b = &src[at..];
    let b = &b[..b.find("\n    }\n").unwrap()];
    // Both give-backs are made by clip_back from the box's settings, the
    // component with them.
    assert_eq!(
        b.matches("clip_back(&chat_id, &clip, &html, &media_json.to_string(), &compose)")
            .count(),
        1,
        "{b}"
    );
    assert_eq!(
        b.matches("clip_back(&chat, &clip, &html, &media_json, &compose)")
            .count(),
        1,
        "{b}"
    );
    let url = "https://x.sharepoint.com/:fl:/g/loopclip";
    let compose = super::Compose {
        loop_component: Some(api::outbox::LoopEmbed {
            component_url: url.into(),
            card_client_id: "cardclip".into(),
        }),
        ..Default::default()
    };
    let media = serde_json::to_string(&[pasted(false)]).unwrap();
    let back = super::clip_back(CHAT, &clip(), BOX_HTML, &media, &compose);
    assert!(back.loop_as_link);
    let html = back.draft["html"].as_str().unwrap();
    assert!(html.starts_with(BOX_HTML), "{html}");
    assert!(html.contains(url), "{html}");
    assert_eq!(back.clip, clip());
    assert_eq!(back.draft["media"][0]["kind"], "pasted");
}

const CHANNEL: &str = "19:0123456789abcdef0123456789abcdef@thread.tacv2";

/// A channel reply as its box sends it: text with a pasted picture, a
/// quote, Important, a time, a Loop component and, if `clip`, a clip.
fn reply(clip: bool) -> super::ThreadReply {
    let clip_json = if clip {
        serde_json::json!({"id": "0-wus-d1-clip", "url": "https://x/clip", "duration": 4000,
            "path": "/home/u/.local/share/ost/clips/c1.mp4"})
    } else {
        serde_json::Value::Null
    };
    super::ThreadReply {
        channel: CHANNEL.into(),
        root: "1797900000009".into(),
        html: "<p>see <img src=\"file:///home/u/.cache/ost/paste/p1.png\"></p>".into(),
        quote: serde_json::to_string(&quote()).unwrap(),
        also_channel: false,
        url_preview: None,
        url_preview_on_send: false,
        app_card: None,
        importance: "high".into(),
        loop_component: Some(api::outbox::LoopEmbed {
            component_url: "https://x.sharepoint.com/:fl:/g/loop1".into(),
            card_client_id: "card1".into(),
        }),
        schedule_ms: Some(1_797_999_000_000),
        clip: clip.then(|| ("<p>clip</p>".to_string(), "0-wus-d1-clip".to_string())),
        clip_files: if clip {
            vec!["/home/u/.local/share/ost/clips/c1.mp4".into()]
        } else {
            Vec::new()
        },
        clip_json,
        session: 41,
    }
}

/// A channel reply that couldn't go is given back whole: to its thread's
/// box (the thread's key), under the sign-in it was sent in, with its HTML
/// (a Loop component as its link after it), pictures, quote, delivery
/// option, time and clip with its recording's files, and no post fields.
#[test]
fn a_channel_reply_that_couldnt_go_is_given_back_whole() {
    for clip in [false, true] {
        let r = reply(clip);
        let media = vec![pasted(true)];
        let back = super::reply_back(&r, &media);
        assert_eq!(back.chat, format!("{CHANNEL};messageid=1797900000009"));
        assert_eq!(back.session, 41);
        assert!(!back.open);
        assert!(back.loop_as_link);
        let d = &back.draft;
        assert_eq!(
            d["html"].as_str().unwrap(),
            super::with_link_after(&r.html, "https://x.sharepoint.com/:fl:/g/loop1")
        );
        assert!(d["html"].as_str().unwrap().contains("loop1"));
        assert_eq!(d["media"], serde_json::json!(media));
        assert_eq!(
            d["quote"]["message_id"],
            serde_json::json!(quote().message_id)
        );
        assert_eq!(d["scheduleAt"], 1_797_999_000_000_i64);
        assert_eq!(d["importance"], "high");
        assert!(d["post"].is_null());
        if clip {
            assert_eq!(back.clip["id"], "0-wus-d1-clip");
            assert_eq!(
                back.clip_files,
                vec!["/home/u/.local/share/ost/clips/c1.mp4".to_string()]
            );
        } else {
            assert!(back.clip.is_null());
            assert!(back.clip_files.is_empty());
        }
    }
    // Without a Loop component or a time: its HTML as it was, no time.
    let mut r = reply(false);
    r.loop_component = None;
    r.schedule_ms = None;
    let back = super::reply_back(&r, &[]);
    assert!(!back.loop_as_link);
    assert_eq!(back.draft["html"].as_str().unwrap(), r.html);
    assert_eq!(back.draft["scheduleAt"], 0);
}

/// A channel reply checks its sign-in first, gives itself back when its
/// pictures can't upload and when refused once they're up (its pictures
/// kept for the box), and there's no upload left without a failure path.
#[test]
fn a_channel_reply_goes_back_rather_than_nowhere() {
    let b = body_of("send_thread_reply_as");
    let at = |s: &str| {
        b.find(s)
            .unwrap_or_else(|| panic!("{s} not in send_thread_reply_as"))
    };
    assert!(at("session_changed(reply.session") < at("upload_compose_pictures_or("));
    let failed = &b[at("move |this| {")..];
    assert!(failed.contains("give_back_to(failed)"), "{failed}");
    assert!(b.contains("let failed = reply_back(&reply, &media);"));
    let refused = &b[at("if let Some(why) = refusal(")..at("let mentions")];
    assert!(
        refused.contains("give_back_to(reply_back(&reply, &media))"),
        "{refused}"
    );
    assert!(!refused.contains("remove_uploaded_pictures"), "{refused}");
    assert!(b.contains("reply.schedule_ms.map(|_| reply_back(&reply, &media))"));
    // Its session is the one at Send: set where the reply is made.
    let src = include_str!("backend_chat.rs");
    let made = src.matches("let reply = ThreadReply {").count();
    assert_eq!(made, 2);
    for (i, _) in src.match_indices("let reply = ThreadReply {") {
        let ctor = &src[i..i + src[i..].find("        };").unwrap()];
        assert!(
            ctor.contains("session: teams_cli::auth::session(),"),
            "{ctor}"
        );
    }
    let no_failure = ["upload_compose_pictures", "("].concat();
    assert!(
        !src.contains(&no_failure),
        "an upload with no failure path is back"
    );
}

/// What a box shows goes, or the message is refused whole: a picture its
/// HTML shows that wouldn't go, and a quote that can't be read, refuse
/// it; plain text's typed `<img` is text (0.6.5's live check, 2026-12-24).
#[test]
fn a_lost_picture_or_an_unreadable_quote_refuses_the_message() {
    let q = serde_json::to_string(&quote()).unwrap();
    assert_eq!(
        super::compose_loss(BOX_HTML, false, &[pasted(false)], &q),
        None
    );
    assert_eq!(
        super::compose_loss(BOX_HTML, false, &[pasted(true)], ""),
        None
    );
    let lost = Some(super::picture_lost_text());
    assert_eq!(super::compose_loss(BOX_HTML, false, &[], ""), lost);
    // (A picture's place left as text is the box's check, picturesLost.)
    assert_eq!(
        super::compose_loss("<p>see \u{fffc}</p>", false, &[], ""),
        None
    );
    assert_eq!(super::compose_loss("see <img src=x>", true, &[], ""), None);
    // A quote in another shape (a message's view) can't be read: refused.
    let view =
        serde_json::json!({ "id": "1797900000001", "sender": "Ay", "text": "q" }).to_string();
    assert!(super::compose_loss(BOX_HTML, false, &[pasted(false)], &view).is_some());
    assert!(super::compose_loss("<p>hi</p>", false, &[], "{").is_some());
}

/// Every way a box's message goes checks it as it had it at Send: through
/// the pictures' upload step (which refuses a lost picture before
/// anything, and gives the message back) or the check itself. A new way
/// building Teams HTML from a box must be listed here, checked or not.
#[test]
fn every_send_way_checks_for_a_lost_picture() {
    let up = body_of("upload_compose_pictures_or");
    let check = up
        .find("        if api::messages::lost_pictures(html, &media) > 0 {")
        .unwrap();
    assert!(
        check < up.find("if !pictures_to_upload(&media)").unwrap(),
        "{up}"
    );
    assert!(up[check..].contains("failed(this);"), "{up}");
    // (Given back after the box let go, never before: queued.)
    assert!(up[check..].contains("qt.queue("), "{up}");
    for (name, html) in [
        ("send_rich_as", "&send.html,"),
        ("send_chat_files_html_as", "&text.html,"),
        ("send_thread_files_html_as", "&html_in,"),
        ("send_thread_reply_as", "&reply.html,"),
        ("send_clip", "&checked,"),
    ] {
        let b = body_of(name);
        assert!(b.contains(html), "{name}");
        assert!(b.contains("upload_compose_pictures_or("), "{name}");
    }
    // (A clip's message goes to the upload step with a lost picture too.)
    assert!(body_of("send_clip").contains(
        "if pictures_to_upload(&media) || api::messages::lost_pictures(&checked, &media) > 0 {"
    ));
    let post = body_of("send_channel_post_as");
    assert!(post.find("compose_loss(").unwrap() < post.find("teams_html_with_media(").unwrap());
    assert!(body_of("send_refusal").contains("compose_loss("));
    // Each function of desktop/src building Teams HTML from a box: a send
    // way above, or one that sends nothing new, each with its reason. A
    // new one fails here until it is listed.
    let checked = [
        ("backend_chat.rs", "finish_rich"), // send_rich_as, after the check
        ("backend_chat.rs", "send_channel_post_as"), // checks itself
        ("backend_chat.rs", "send_thread_reply_as"), // after its upload step
        ("backend_chat.rs", "send_files_in"), // after the files ways' upload step
        ("backend_chat.rs", "clip_send_html"), // send_clip, after its upload step
        ("backend_chat.rs", "sent_len"),    // a size, nothing sent
        ("backend_chat.rs", "compose_too_large"), // a size, nothing sent
        // Edits of a sent or scheduled message: their edit form, not a
        // box's new message.
        ("backend_chat.rs", "edit_message_rich"),
        ("backend_chat.rs", "edit_message_with"),
        ("backend_chat.rs", "edit_scheduled"),
        // A kept draft's roamed form (Teams' drafts resource): nothing sent.
        ("backend.rs", "draft_teams_form"),
        // The share dialog's note: a text box with no pictures.
        ("backend_files.rs", "share_action"),
    ];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen = 0;
    for e in std::fs::read_dir(&dir).unwrap().flatten() {
        let file = e.file_name().to_string_lossy().to_string();
        if !file.ends_with(".rs") || file.ends_with("_tests.rs") {
            continue;
        }
        let src = std::fs::read_to_string(e.path()).unwrap();
        let mut fn_name = String::new();
        for line in src.lines() {
            let t = line.trim_start();
            for p in ["pub fn ", "pub(super) fn ", "pub(crate) fn ", "fn "] {
                if let Some(rest) = t.strip_prefix(p) {
                    fn_name = rest.split(['(', '<']).next().unwrap_or("").to_string();
                }
            }
            if line.contains("teams_html_with_media(") && !t.starts_with("//") {
                seen += 1;
                assert!(
                    checked.contains(&(file.as_str(), fn_name.as_str())),
                    "{file}: {fn_name} builds Teams HTML unlisted"
                );
            }
        }
    }
    assert!(seen >= checked.len(), "{seen}");
}

/// A picture named from outside this profile's own folder for them (the
/// person's own file) stays when its message has gone, or when it goes
/// nowhere after a sign-in change: only OST's own copies are deleted.
#[test]
fn a_picture_file_outside_the_profiles_folder_is_never_deleted() {
    let dir = std::env::temp_dir().join(format!("ost-pic-keep-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("mine.png");
    std::fs::write(&file, b"png").unwrap();
    let src = format!("file://{}", file.display());
    let mine = api::messages::ComposeMedia {
        src: src.clone(),
        path: src,
        ..pasted(true)
    };
    super::remove_picture_files(std::slice::from_ref(&mine));
    assert!(file.exists());
    assert!(super::session_changed(
        teams_cli::auth::session().wrapping_add(1),
        std::slice::from_ref(&mine)
    ));
    assert!(file.exists());
    std::fs::remove_file(&file).unwrap();
    std::fs::remove_dir(&dir).unwrap();
}

/// A picture still to upload whose file is gone (the person's most likely
/// way into 0.6.5's live check's loss): the message is back whole with
/// why, before the upload starts; one whose file is there goes on, and an
/// uploaded one isn't looked at.
#[test]
fn a_picture_whose_file_is_gone_gives_the_message_back() {
    let dir = std::env::temp_dir().join(format!("ost-pic-gone-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("p.png");
    std::fs::write(&file, b"png").unwrap();
    let src = format!("file://{}", file.display());
    let here = api::messages::ComposeMedia {
        src: src.clone(),
        path: src,
        ..pasted(false)
    };
    assert_eq!(super::unreadable_picture(std::slice::from_ref(&here)), None);
    std::fs::remove_file(&file).unwrap();
    assert!(super::unreadable_picture(std::slice::from_ref(&here)).is_some());
    // (Already uploaded: its file isn't needed.)
    let up = api::messages::ComposeMedia {
        id: "0-wus-d10-x".into(),
        ..here.clone()
    };
    assert_eq!(super::unreadable_picture(&[up]), None);
    // A folder in its place isn't a file.
    std::fs::create_dir(&file).unwrap();
    assert!(super::unreadable_picture(std::slice::from_ref(&here)).is_some());
    std::fs::remove_dir(&file).unwrap();
    std::fs::remove_dir(&dir).unwrap();
    // The upload step asks first, and gives the message back.
    let up = body_of("upload_compose_pictures_or");
    let at = up
        .find("        if let Some(why) = unreadable_picture(&media) {")
        .unwrap();
    assert!(at < up.find("runtime().spawn(").unwrap(), "{up}");
    assert!(up[at..].contains("failed(this);"), "{up}");
}

/// Pasted pictures uploaded for a message whose sign-in changed before
/// they were up: every caller drops that message, so their references and
/// BlurHashes are never set for the next one (under the other account it
/// carried them; Codex on #939). Under the same sign-in they are.
#[test]
fn pictures_uploaded_under_another_sign_in_never_go_with_the_next_message() {
    let up = api::messages::ComposeMedia {
        id: "0-wus-d10-a".into(),
        ..pasted(false)
    };
    let hashes = vec![("LEHV6n".to_string(), "0-wus-d10-a".to_string())];
    assert_eq!(
        super::staged_picture_refs(std::slice::from_ref(&up), hashes.clone(), 7, 7),
        Some((vec!["0-wus-d10-a".to_string()], hashes.clone()))
    );
    assert_eq!(
        super::staged_picture_refs(std::slice::from_ref(&up), hashes.clone(), 7, 8),
        None
    );
    // (No pasted picture: nothing to set.)
    let sticker = api::messages::ComposeMedia {
        kind: "image".into(),
        ..up.clone()
    };
    assert_eq!(super::staged_picture_refs(&[sticker], hashes, 7, 7), None);
    // One place sets them for every caller: the upload, with the sign-in
    // it started under; nowhere else in desktop/src sets them.
    let up = body_of("upload_compose_pictures_or");
    let start = up
        .find("let session = teams_cli::auth::session();")
        .unwrap();
    assert!(start < up.find("runtime().spawn(").unwrap(), "{up}");
    assert!(
        up.contains("staged_picture_refs(&media, hashes, session, teams_cli::auth::session())"),
        "{up}"
    );
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut setters = 0;
    let mut callers = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if !name.ends_with(".rs") || name.ends_with("_tests.rs") {
            continue;
        }
        let src = std::fs::read_to_string(&p).unwrap();
        setters +=
            src.matches("next_ams_refs = ").count() + src.matches("next_blur_hash = ").count();
        callers += src.matches(".upload_compose_pictures_or(").count();
    }
    assert_eq!(setters, 2, "only the upload sets them");
    assert!(callers >= 5, "{callers}");
}

/// A message whose pictures upload first (a rich one, a clip's) clears
/// its chat's draft once it goes only when that draft is still the one at
/// Send (Codex on #939 for the clip's): the draft unchanged since Send goes.
#[test]
fn the_draft_unchanged_since_send_goes_once_sent() {
    assert!(super::draft_still_at_send(Some(5), Some(5)));
}

/// A newer draft (another message written while the pictures uploaded,
/// kept when you left the chat) stays.
#[test]
fn a_draft_written_since_send_stays() {
    assert!(!super::draft_still_at_send(Some(5), Some(9)));
    // (None at Send, one written since.)
    assert!(!super::draft_still_at_send(None, Some(9)));
}

/// The clip's send takes the draft at Send before its pictures upload and
/// asks the same check when they're up (send_with_clip_to's own never
/// clears: false).
#[test]
fn a_clips_send_clears_only_the_draft_it_had_at_send() {
    let clip = body_of("send_clip");
    let at = clip.find("let draft_at_send = self").unwrap();
    assert!(
        at < clip.find("upload_compose_pictures_or(").unwrap(),
        "{clip}"
    );
    assert!(
        clip.contains("let clears = clears && draft_still_at_send(draft_at_send, now);"),
        "{clip}"
    );
    let rich = body_of("sent_draft_is_done");
    assert!(rich.contains("draft_still_at_send("), "{rich}");
}

/// A message with a card picked from an app (no link: the box can't make
/// it again from its text) that comes back to its box says so: rich and
/// window messages (rich_back), clip messages (clip_back) and channel
/// replies (reply_back) mark their drafts, and both ways a message goes
/// back (give_back_to, rich_failed) tell the writer. A link's card isn't
/// marked: the box makes it again from the link.
#[test]
fn a_message_back_without_its_apps_card_says_so() {
    let picked = || api::link_unfurl::AppCard {
        app_id: "app-polls".into(),
        ..Default::default()
    };
    let linked = || api::link_unfurl::AppCard {
        url: "https://example.com/poll".into(),
        app_id: "app-polls".into(),
        ..Default::default()
    };
    // A rich message, and a chat window's.
    let mut chat = ChatRust::showing_for_tests(CHAT);
    chat.next_app_card = Some(picked());
    let send = chat.rich_send(BOX_HTML.into(), Vec::new()).unwrap();
    assert_eq!(chat.rich_back(send).unwrap().draft["appCardLost"], true);
    chat.next_app_card = Some(picked());
    let send = chat.window_send(OTHER.into(), BOX_HTML.into(), Vec::new(), None);
    assert_eq!(chat.rich_back(send).unwrap().draft["appCardLost"], true);
    chat.next_app_card = Some(linked());
    let send = chat.rich_send(BOX_HTML.into(), Vec::new()).unwrap();
    assert!(
        chat.rich_back(send)
            .unwrap()
            .draft
            .get("appCardLost")
            .is_none()
    );
    let send = chat.rich_send(BOX_HTML.into(), Vec::new()).unwrap();
    assert!(
        chat.rich_back(send)
            .unwrap()
            .draft
            .get("appCardLost")
            .is_none()
    );
    // A clip message.
    let media = serde_json::to_string(&[pasted(false)]).unwrap();
    let compose = super::Compose {
        app_card: Some(picked()),
        ..Default::default()
    };
    let back = super::clip_back(CHAT, &clip(), BOX_HTML, &media, &compose);
    assert_eq!(back.draft["appCardLost"], true);
    let compose = super::Compose {
        app_card: Some(linked()),
        ..Default::default()
    };
    let back = super::clip_back(CHAT, &clip(), BOX_HTML, &media, &compose);
    assert!(back.draft.get("appCardLost").is_none());
    // A channel reply.
    let mut r = reply(false);
    r.app_card = Some(picked());
    assert_eq!(super::reply_back(&r, &[]).draft["appCardLost"], true);
    r.app_card = Some(linked());
    assert!(
        super::reply_back(&r, &[])
            .draft
            .get("appCardLost")
            .is_none()
    );
    // Both ways back say it.
    let src = include_str!("backend_chat.rs");
    for f in [
        "    pub(super) fn give_back_to(",
        "    pub(super) fn rich_failed(",
    ] {
        let at = src.find(f).unwrap();
        let b = &src[at..];
        let b = &b[..b.find("\n    }\n").unwrap()];
        assert!(b.contains("say_app_card_lost(&back.draft);"), "{f}");
    }
    // As a toast long enough to read (an error toast closes in 2 s): the
    // status keeps why the message didn't go (the picture's upload, or a
    // picture that would go empty).
    let at = src.find("pub(super) fn say_app_card_lost(").unwrap();
    let b = &src[at..];
    let b = &b[..b.find("\n}\n").unwrap()];
    assert!(b.contains("core_folder_toast("), "{b}");
    assert!(b.contains("\"error\""), "{b}");
    assert!(!b.contains("core_status"), "{b}");
}
