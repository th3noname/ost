// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A message with files that can't go comes back where it was typed
//! (TASK-1014): its text, quote, delivery option and files, those already
//! uploaded as their records; never under another sign-in. Before, the
//! status bar showed a cut-off error and everything was gone. When the
//! post went out and its answer was lost, it comes back all the same and
//! the status bar says to check the chat first.

use super::{
    FilesText, Returned, UPLOADED_LINE, current_upload, draft_row_name, file_line_names,
    file_stamp, files_back_draft, files_may_have_gone, files_not_sent_text, is_reply_key,
    keep_returned_files, named_files, offer_ends, offer_starts, reply_channel, returned_draft,
    returned_file_lines, returns_text, take_marker, take_returned_files_of,
};
use serde_json::json;
use std::collections::HashMap;
use teams_cli::api;

fn http(status: u16) -> anyhow::Error {
    anyhow::Error::new(api::client::HttpError {
        status,
        url: "https://teams.example/v1/users/ME/conversations/c/messages".into(),
        body: String::new(),
        retry_after: None,
    })
    .context("Chat POST failed")
}

/// A request's error from reqwest, as the post gets it: `listen` set, to
/// a port that takes the connection and never answers (a lost answer);
/// else to a port nothing listens on (no network).
fn reqwest_error(listen: bool) -> anyhow::Error {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    // (Not listening: closed before the request, so it's refused.)
    let _kept = if listen {
        Some(listener)
    } else {
        drop(listener);
        None
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let e = rt
        .block_on(async {
            reqwest::Client::builder()
                .timeout(std::time::Duration::from_millis(300))
                .build()
                .unwrap()
                .post(format!("http://127.0.0.1:{port}/messages"))
                .body("{}")
                .send()
                .await
        })
        .unwrap_err();
    anyhow::Error::new(e).context("Chat POST failed")
}

#[test]
fn a_throttled_or_refused_post_was_not_sent() {
    assert!(!files_may_have_gone(&http(429), true));
    assert!(!files_may_have_gone(&http(400), true));
    assert!(!files_may_have_gone(&http(403), true));
    // The shared chat-service gate refusing at once (its text only).
    assert!(!files_may_have_gone(
        &anyhow::anyhow!("chat service throttled: HTTP 429 (wait 30 s)"),
        true
    ));
}

#[test]
fn no_network_means_not_sent() {
    let e = reqwest_error(false);
    assert!(!files_may_have_gone(&e, true), "{e:#}");
}

#[test]
fn a_lost_answer_or_a_server_error_may_have_gone() {
    let e = reqwest_error(true);
    assert!(files_may_have_gone(&e, true), "{e:#}");
    assert!(files_may_have_gone(&http(503), true));
    assert!(files_may_have_gone(&http(500), true));
    // Before the post (an upload failed), it didn't, whatever the error.
    assert!(!files_may_have_gone(&e, false));
    assert!(!files_may_have_gone(&http(503), false));
    // Nothing reached the service (the sign-in, say).
    assert!(!files_may_have_gone(
        &anyhow::anyhow!("No skype token"),
        true
    ));
}

#[test]
fn the_status_says_where_it_is_and_never_that_a_sent_one_wasnt() {
    let names = vec!["report.docx".to_string(), "plan.xlsx".to_string()];
    assert_eq!(
        files_not_sent_text(Returned::Box, false, true, &names, true, None),
        "Couldn't confirm that the message with files was sent. It's back in its box. \
         Check the chat before you send it again."
    );
    assert_eq!(
        files_not_sent_text(Returned::Box, false, true, &names, false, None),
        "Couldn't send the message with files. It's back in its box."
    );
    // No box showed the chat: its draft and files are there when it opens.
    assert_eq!(
        files_not_sent_text(Returned::Kept, false, false, &names, false, None),
        "Couldn't send the message with files. It's back in its box when you open the chat."
    );
    // A channel post's reply: its reply box doesn't take it back. Its text
    // is in Drafts (its post's reply box takes it); its files are named
    // to attach again.
    assert_eq!(
        files_not_sent_text(Returned::Kept, true, true, &names, false, None),
        "Couldn't send the message with files. Its text is in Drafts. \
         Attach report.docx, plan.xlsx again."
    );
    // (No text: nothing in Drafts.)
    assert_eq!(
        files_not_sent_text(Returned::Kept, true, false, &names, false, None),
        "Couldn't send the message with files. Attach report.docx, plan.xlsx again."
    );
    // Many files: the first three, and how many more.
    let many: Vec<String> = ["a.pdf", "b.pdf", "c.pdf", "d.pdf", "e.pdf"]
        .map(String::from)
        .to_vec();
    assert_eq!(
        files_not_sent_text(Returned::Kept, true, false, &many, false, None),
        "Couldn't send the message with files. Attach a.pdf, b.pdf, c.pdf and 2 more again."
    );
    // Signed out since: nowhere, never "back in its box".
    let gone = files_not_sent_text(Returned::Nowhere, false, true, &names, false, None);
    assert!(
        !gone.contains("back in its box") && gone.contains("Attach"),
        "{gone}"
    );
}

/// A message with files that surely didn't go says why, as every refused
/// action does (TASK-1013's reason, kept through the 0.6.4 merge); one
/// that may have gone doesn't guess, and no reason known keeps the plain
/// sentence.
#[test]
fn the_status_says_why_a_message_with_files_didnt_go() {
    let names = vec!["report.docx".to_string()];
    let e = anyhow::anyhow!("The network is down");
    assert_eq!(
        files_not_sent_text(Returned::Box, false, true, &names, false, Some(&e)),
        "Couldn't send the message with files: The network is down. It's back in its box."
    );
    // (Its own full stop isn't doubled.)
    let dot = anyhow::anyhow!("The network is down.");
    assert_eq!(
        files_not_sent_text(Returned::Box, false, true, &names, false, Some(&dot)),
        "Couldn't send the message with files: The network is down. It's back in its box."
    );
    // A server's words with a link: the link isn't shown (short_error).
    let url = anyhow::anyhow!("error sending request for url (https://files.example/x?sig=1)");
    let said = files_not_sent_text(Returned::Box, false, true, &names, false, Some(&url));
    assert!(
        said.starts_with("Couldn't send the message with files: "),
        "{said}"
    );
    assert!(
        !said.contains("https://") && !said.contains("sig="),
        "{said}"
    );
    // A reason that passes with time (a throttle): the sentence isn't one
    // the next request that works clears (clear_status_after_success), so
    // "It's back in its box" and "Attach … again" stay.
    let busy = http(429);
    assert!(api::client::is_passing_error(&api::client::display_error(
        &busy, 200
    )));
    let said = files_not_sent_text(Returned::Kept, true, false, &names, false, Some(&busy));
    assert!(said.contains("Attach report.docx again."), "{said}");
    assert!(!api::client::is_passing_error(&said), "{said}");
    // Maybe sent: no reason, the same words as before.
    assert_eq!(
        files_not_sent_text(Returned::Box, false, true, &names, true, Some(&e)),
        "Couldn't confirm that the message with files was sent. It's back in its box. \
         Check the chat before you send it again."
    );
    // No reason known (none, or no words for it): the plain sentence.
    assert_eq!(
        files_not_sent_text(Returned::Box, false, true, &names, false, None),
        "Couldn't send the message with files. It's back in its box."
    );
    let blank = anyhow::anyhow!("");
    assert_eq!(
        files_not_sent_text(Returned::Box, false, true, &names, false, Some(&blank)),
        "Couldn't send the message with files. It's back in its box."
    );
    // The send's own failure is what it's given.
    let src = include_str!("backend_chat.rs");
    assert!(
        src.contains("files_not_sent_text(to, reply, in_drafts, &names, maybe_sent, Some(&e))"),
        "the failed send passes its error"
    );
}

#[test]
fn three_files_are_named_and_more_are_counted() {
    let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(named_files(&names(&["a"])), "a");
    assert_eq!(named_files(&names(&["a", "b", "c"])), "a, b, c");
    assert_eq!(
        named_files(&names(&["a", "b", "c", "d"])),
        "a, b, c and 1 more"
    );
    // A name with "%2" in it is left as it is.
    assert_eq!(
        named_files(&names(&["50%2.xlsx", "b", "c", "d", "e", "f"])),
        "50%2.xlsx, b, c and 3 more"
    );
}

/// A channel reply's draft in Drafts: named by its channel, as Teams'
/// Drafts (before, by the chats list, which has no such id: no name).
#[test]
fn a_reply_draft_is_named_by_its_channel() {
    let teams = json!([{
        "name": "OST Team",
        "channels": [{ "id": "19:ch@thread.tacv2", "name": "General" }],
    }]);
    let chats = vec![
        json!({ "id": "19:a_b@unq.gbl.spaces", "name": "OST Test 2", "peerMri": "8:orgid:b" }),
    ];
    assert_eq!(
        draft_row_name("19:ch@thread.tacv2;messageid=1797900000001", &chats, &teams),
        ("OST Team > General".to_string(), String::new())
    );
    assert_eq!(
        draft_row_name("19:a_b@unq.gbl.spaces", &chats, &teams),
        ("OST Test 2".to_string(), "8:orgid:b".to_string())
    );
    // Its channel not listed (yet): no name, as before.
    assert_eq!(
        draft_row_name("19:other@thread.tacv2;messageid=1", &chats, &teams).0,
        ""
    );
}

#[test]
fn a_reply_is_told_apart_and_its_files_named() {
    assert!(is_reply_key("19:abc@thread.tacv2;messageid=1797900000001"));
    assert!(!is_reply_key("19:abc@thread.tacv2"));
    assert!(!is_reply_key("19:a_b@unq.gbl.spaces"));
    assert_eq!(
        reply_channel("19:abc@thread.tacv2;messageid=1797900000001"),
        "19:abc@thread.tacv2"
    );
    assert_eq!(reply_channel("19:abc@thread.tacv2"), "19:abc@thread.tacv2");
    let lines = vec![
        "file:///home/u/my%20notes.txt".to_string(),
        format!(
            "{UPLOADED_LINE}{}",
            json!({ "path": "/home/u/report.docx", "record": {} })
        ),
        format!(
            "reshare:{}",
            json!({ "id": "o", "path": "/home/u/photo.png" })
        ),
        format!("cloud:{}", json!({ "name": "plan.xlsx" })),
    ];
    assert_eq!(
        file_line_names(&lines),
        vec!["my notes.txt", "report.docx", "photo.png", "plan.xlsx"]
    );
}

/// An upload's record goes again only for the file as it was uploaded:
/// changed on disk since (its size or time), or gone, it's uploaded again.
#[test]
fn a_file_changed_since_its_upload_is_uploaded_again() {
    let dir = std::env::temp_dir().join(format!("ost-files-back-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("report.txt");
    std::fs::write(&f, b"first").unwrap();
    // A time in ns is above 2^53: JavaScript would make this one
    // 1797900000123456800, so it goes to the box and back as a string.
    std::fs::File::options()
        .write(true)
        .open(&f)
        .unwrap()
        .set_modified(
            std::time::UNIX_EPOCH + std::time::Duration::from_nanos(1_797_900_000_123_456_789),
        )
        .unwrap();
    let (size, at) = file_stamp(&f).unwrap();
    assert_eq!(at, 1_797_900_000_123_456_789);
    let path = f.to_str().unwrap().to_string();
    let line = |size: u64, at: &str| json!({ "path": path, "record": { "fileName": "report.txt" }, "size": size, "mtime": at });
    let at = "1797900000123456789";
    assert_eq!(
        current_upload(&line(size, at)),
        Some(json!({ "fileName": "report.txt" }))
    );
    // As a number it isn't taken (JavaScript's, rounded, never matches).
    let mut number = line(size, at);
    number["mtime"] = json!(1_797_900_000_123_456_789_u64);
    assert_eq!(current_upload(&number), None);
    assert_eq!(current_upload(&line(size, "1797900000123456800")), None);
    // Corrected since: same name, other content.
    assert_eq!(current_upload(&line(size + 1, at)), None);
    assert_eq!(current_upload(&line(size, "1797900000123456790")), None);
    std::fs::write(&f, b"corrected!").unwrap();
    assert_eq!(current_upload(&line(size, at)), None);
    // No size or time kept, or the file gone: uploaded again.
    let mut bare = line(size, at);
    bare.as_object_mut().unwrap().remove("mtime");
    assert_eq!(current_upload(&bare), None);
    std::fs::remove_file(&f).unwrap();
    assert_eq!(current_upload(&line(size, at)), None);
    std::fs::remove_dir(&dir).unwrap();
}

#[test]
fn files_uploaded_before_a_failure_come_back_as_their_records() {
    let lines = vec![
        "/home/u/a.txt".to_string(),
        format!("cloud:{}", json!({ "name": "plan.xlsx" })),
        "file:///home/u/b%20c.txt".to_string(),
        "/home/u/d.txt".to_string(),
    ];
    // Uploads stopped at the third file (the first two made their records).
    let records = vec![
        json!({ "fileName": "a.txt" }),
        json!({ "fileName": "plan.xlsx" }),
    ];
    let stamps = vec![Some((5, 1_797_900_000_123_456_789)), None];
    let back = returned_file_lines(&lines, &records, &stamps);
    assert_eq!(back.len(), 4);
    let a: serde_json::Value =
        serde_json::from_str(back[0].strip_prefix(UPLOADED_LINE).unwrap()).unwrap();
    assert_eq!(
        a,
        json!({
            "path": "/home/u/a.txt",
            "record": { "fileName": "a.txt" },
            "size": 5,
            "mtime": "1797900000123456789",
        })
    );
    // As text in the line (its time as a string, JavaScript keeps it).
    assert!(
        back[0].contains(r#""mtime":"1797900000123456789""#),
        "{}",
        back[0]
    );
    // Its size and time unread as it went up: not kept as uploaded.
    assert_eq!(
        returned_file_lines(&lines[..1], &records[..1], &[None]),
        lines[..1].to_vec()
    );
    // A cloud file is only shared again: its line as it was.
    assert_eq!(back[1], lines[1]);
    // Not uploaded yet: as they were.
    assert_eq!(back[2], lines[2]);
    assert_eq!(back[3], lines[3]);
    // Every upload made, the post failed: all of them as records, a file
    // address as its path.
    let all = returned_file_lines(
        &lines[2..3],
        &[json!({ "fileName": "b c.txt" })],
        &[Some((3, 4))],
    );
    let b: serde_json::Value =
        serde_json::from_str(all[0].strip_prefix(UPLOADED_LINE).unwrap()).unwrap();
    assert_eq!(b["path"], "/home/u/b c.txt");
    // A record from an earlier try stays as it is.
    let again = returned_file_lines(&back[..1], &[json!({ "fileName": "a.txt" })], &[None]);
    assert_eq!(again, back[..1].to_vec());
}

#[test]
fn the_message_comes_back_as_its_box_had_it() {
    let plain = files_back_draft("see the notes\nsecond line", None, "urgent");
    assert_eq!(plain["text"], "see the notes\nsecond line");
    assert_eq!(plain["html"], "<p>see the notes<br>second line</p>");
    assert_eq!(plain["importance"], "urgent");
    assert_eq!(plain["scheduleAt"], 0);
    assert!(plain["quote"].is_null());
    assert!(returns_text(&plain));

    let quote = api::messages::Quote {
        message_id: "1797900000001".into(),
        sender_name: "OST Test 2".into(),
        preview: "the quoted words".into(),
        ..Default::default()
    };
    let rich = FilesText {
        html: "<html><body><p>with <b>bold</b></p></body></html>".into(),
        media: vec![api::messages::ComposeMedia {
            src: "file:///home/u/.cache/ost/pasted/p.png".into(),
            kind: "pasted".into(),
            ..Default::default()
        }],
        quote: Some(quote),
    };
    let r = files_back_draft("", Some(&rich), "high");
    assert_eq!(r["html"], rich.html);
    assert_eq!(r["text"].as_str().unwrap().trim(), "with bold");
    assert_eq!(r["quote"]["preview"], "the quoted words");
    assert_eq!(r["media"][0]["kind"], "pasted");
    assert_eq!(r["importance"], "high");

    // Files alone: nothing for a draft (they're kept for the chat's box).
    assert!(!returns_text(&files_back_draft("", None, "")));
}

/// TASK-1024 (Codex on #901): a clip's announcement with no text whose
/// banner picture couldn't upload, with no box to take it, keeps its post's
/// fields as its channel's draft: a post's fields count as something to
/// bring back, and that draft has no text of its own (not a picture's
/// placeholder the box would take as its text). An untouched composer's
/// fields don't count.
#[test]
fn a_posts_fields_alone_come_back_as_its_draft() {
    let fields = |subject: &str| {
        json!({ "subject": subject, "title": "", "theme": "", "image": "", "imageWidth": 0,
                "imageHeight": 0, "replyPermission": "", "crossPost": [] })
    };
    let back = |post: serde_json::Value| {
        json!({ "text": "", "html": "", "media": [], "quote": null, "importance": "",
                "scheduleAt": 0, "richExport": true, "post": post })
    };
    assert!(returns_text(&back(fields("Plans"))));
    let mut banner = fields("");
    banner["theme"] = json!("0");
    banner["image"] = json!("/tmp/banner.png");
    assert!(returns_text(&back(banner)));
    assert!(!returns_text(&back(fields(" "))));
    assert!(!returns_text(&back(serde_json::Value::Null)));
    let d = returned_draft(back(fields("Plans")), super::Draft::default());
    assert_eq!(d.text, "");
    assert_eq!(d.post.as_ref().unwrap()["subject"], "Plans");
    // With a draft typed since: that text alone, no empty line first.
    let since = super::Draft {
        text: "typed since".into(),
        ..Default::default()
    };
    let d = returned_draft(back(fields("Plans")), since);
    assert_eq!(d.text, "typed since");
    assert_eq!(d.post.as_ref().unwrap()["subject"], "Plans");
    // (Its pictures alone still show one in Drafts.)
    let mut pictures = back(serde_json::Value::Null);
    pictures["media"] = json!([{ "src": "file:///tmp/p.png", "kind": "pasted" }]);
    pictures["html"] = json!("<p><img src=\"file:///tmp/p.png\"></p>");
    assert_eq!(
        returned_draft(pictures, super::Draft::default()).text,
        "\u{1F5BC}"
    );
}

/// A box with every field set, its send failed: what comes back is what a
/// second Send sends, field by field. Its HTML (RichText's export) goes
/// back through the importer (not as Qt's HTML, which drops code blocks,
/// quotes and inline code); a delivery option set back to normal comes
/// back normal; a message with files has no clip to bring back (a clip
/// goes on its own first, and one taken off stays off).
#[test]
fn every_field_comes_back_as_it_was_sent() {
    let html = "<p>run <code>ls -l</code> first</p><blockquote><p>the quoted words</p></blockquote>\
                <p itemtype=\"http://schema.skype.com/CodeBlockEditor\" id=\"codeBlockEditor-1\">&nbsp;</p>\
                <pre class=\"language-rust\" itemid=\"codeBlockEditor-1\"><code>let a = 1;</code></pre>\
                <p><img src=\"file:///home/u/.cache/ost/pasted/p.png\"></p>";
    let rich = FilesText {
        html: html.into(),
        media: vec![api::messages::ComposeMedia {
            src: "file:///home/u/.cache/ost/pasted/p.png".into(),
            kind: "pasted".into(),
            ..Default::default()
        }],
        quote: Some(api::messages::Quote {
            message_id: "1797900000001".into(),
            sender_name: "OST Test 2".into(),
            preview: "quoted".into(),
            ..Default::default()
        }),
    };
    // Important set back to normal before Send: "".
    let d = files_back_draft("", Some(&rich), "");
    assert_eq!(d["html"], html);
    assert_eq!(d["media"], serde_json::to_value(&rich.media).unwrap());
    assert_eq!(d["quote"], serde_json::to_value(&rich.quote).unwrap());
    assert_eq!(d["importance"], "");
    assert_eq!(d["scheduleAt"], 0);
    assert!(d.get("clip").is_none(), "{d}");
    // Read by the importer (setDraftState's importRich), not Qt's HTML.
    assert!(d.get("qtHtml").is_none(), "{d}");
    assert_eq!(d["richExport"], true);
    // What the importer gets from it: the code block, the quote and the
    // inline code as the box's own.
    let blocks = api::compose_blocks::compose_blocks(html);
    assert!(
        blocks
            .iter()
            .any(|b| b.kind == "code" && b.lang == "rust" && b.text == "let a = 1;"),
        "{blocks:?}"
    );
    assert!(
        blocks
            .iter()
            .any(|b| b.quote && b.html.contains("the quoted words")),
        "{blocks:?}"
    );
    assert!(
        blocks
            .iter()
            .any(|b| b.html.contains(api::compose_blocks::INLINE_CODE_MARK)),
        "{blocks:?}"
    );
    // Kept for its chat (no box showed it): the draft is RichText's too,
    // with nothing it didn't have.
    let kept = returned_draft(d.clone(), Default::default());
    assert!(!kept.qt_html);
    assert_eq!(kept.html, html);
    assert_eq!(kept.importance, "");
    assert_eq!(kept.schedule_ms, 0);
    assert_eq!(kept.quote, rich.quote);
    // A plain one too.
    let plain = files_back_draft("a\nb", None, "urgent");
    assert!(
        plain.get("qtHtml").is_none() && plain["richExport"] == true,
        "{plain}"
    );
    assert!(!returned_draft(plain, Default::default()).qt_html);
}

#[test]
fn kept_files_go_to_their_chat_once_under_the_same_sign_in() {
    let mut kept = HashMap::new();
    keep_returned_files(
        &mut kept,
        "19:a@thread.v2",
        7,
        vec!["/x".into(), "/y".into()],
    );
    keep_returned_files(
        &mut kept,
        "19:a@thread.v2",
        7,
        vec!["/y".into(), "/z".into()],
    );
    assert!(take_returned_files_of(&mut kept, "19:b@thread.v2", 7).is_empty());
    assert_eq!(
        take_returned_files_of(&mut kept, "19:a@thread.v2", 7),
        vec!["/x", "/y", "/z"]
    );
    assert!(take_returned_files_of(&mut kept, "19:a@thread.v2", 7).is_empty());
    // Signed in again since: not handed to the other sign-in.
    keep_returned_files(&mut kept, "19:a@thread.v2", 7, vec!["/x".into()]);
    assert!(take_returned_files_of(&mut kept, "19:a@thread.v2", 8).is_empty());
    assert!(kept.is_empty());
    // Kept under a newer sign-in, the older ones go.
    keep_returned_files(&mut kept, "19:a@thread.v2", 7, vec!["/old".into()]);
    keep_returned_files(&mut kept, "19:a@thread.v2", 8, vec!["/new".into()]);
    assert_eq!(
        take_returned_files_of(&mut kept, "19:a@thread.v2", 8),
        vec!["/new"]
    );
}

/// A chat in its own window sends its message and its files with the
/// delivery option its box set just before (ComposeSend's "window" path);
/// 0.6.4 sent them without their Important or Urgent mark.
#[test]
fn a_chat_windows_sends_take_its_delivery_option() {
    let src = include_str!("backend_chat.rs");
    // (The message's: window_send, send_paths_tests.)
    for name in ["window_send", "send_chat_window_files"] {
        let at = src
            .find(&format!("    pub fn {name}("))
            .or_else(|| src.find(&format!("    pub(super) fn {name}(")))
            .unwrap();
        let b = &src[at..];
        let body = &b[..b.find("\n    }\n").unwrap()];
        assert!(
            body.contains("std::mem::take(&mut ") && body.contains("next_importance)"),
            "{name}"
        );
        assert!(!body.contains("String::new(),\n        );"), "{name}");
        assert!(!body.contains("None, String::new())"), "{name}");
    }
}

/// Every way a message with files goes (a chat's box, its formatted
/// text, a chat window and the Shared tab, a thread's reply with or
/// without formatting) ends in send_files_in, whose failure hands the
/// message back through give_back; nothing is left as a raw error.
#[test]
fn every_file_send_hands_a_failure_back() {
    let src = include_str!("backend_chat.rs");
    let body = |name: &str| {
        let at = src
            .find(&format!("    pub(super) fn {name}("))
            .or_else(|| src.find(&format!("    pub fn {name}(")))
            .unwrap();
        let b = &src[at..];
        b[..b.find("\n    }\n").unwrap()].to_string()
    };
    for caller in [
        "send_files",
        "send_chat_files_html_as",
        "send_chat_window_files",
        "send_thread_files",
        "send_thread_files_html_as",
    ] {
        assert!(body(caller).contains("self.send_files_in("), "{caller}");
    }
    let f = body("send_files_in");
    assert!(f.contains("this.as_mut().give_back_to(RichBack {"));
    assert!(f.contains("files_back_draft(&text, editor_html.as_ref(), &importance)"));
    assert!(f.contains("returned_file_lines(&lines, &files, &stamps)"));
    // A changed file's upload isn't sent: its record only while current.
    assert!(f.contains("match current_upload(&v) {"));
    assert!(f.contains("files_may_have_gone(&e, posted)"));
    // A reply with text: "In Drafts" (its post's reply box takes it).
    assert!(f.contains("let in_drafts = reply && returns_text(&draft);"));
    assert!(!f.contains("Err(e) => core_status(QString::from(short_error(&e)"));
    // A reply's uploaded pictures stay until it has gone (they come back
    // with it otherwise).
    assert!(!body("send_thread_files_html_as").contains("Self::remove_uploaded_pictures(&media)"));
    assert!(f.contains("Self::remove_uploaded_pictures(&pictures)"));
}

/// A message that fails twice in a row comes back both times: each offer
/// starts with no box having taken it and ends clearing the marker, and
/// every way back (a message with pictures, with files, a scheduled one)
/// offers it through hand_back. Before, a message with pictures left the
/// marker set, so its second failure was refused by the box and only its
/// options were kept: the text was lost.
#[test]
fn a_second_failure_in_a_row_comes_back_too() {
    let mut marker = None;
    for round in 0..2 {
        offer_starts(&mut marker);
        assert!(
            take_marker(&mut marker, "19:a@thread.v2", false),
            "round {round}"
        );
        // (One box only: a second box offered the same message refuses it.)
        assert!(!take_marker(&mut marker, "19:a@thread.v2", false));
        assert_eq!(
            offer_ends(&mut marker, "19:a@thread.v2"),
            (true, false),
            "round {round}"
        );
        assert_eq!(marker, None);
    }
    // No box took it, or a box of another chat: kept, not shown.
    offer_starts(&mut marker);
    assert_eq!(offer_ends(&mut marker, "19:a@thread.v2"), (false, false));
    offer_starts(&mut marker);
    assert!(take_marker(&mut marker, "19:b@thread.v2", true));
    assert_eq!(offer_ends(&mut marker, "19:a@thread.v2"), (false, false));
    assert_eq!(marker, None);

    // Every offer goes through hand_back, the only emitter.
    let src = include_str!("backend_chat.rs");
    assert_eq!(src.matches(".compose_returned(").count(), 1);
    let body = |name: &str| {
        let at = src.find(&format!("fn {name}(")).unwrap();
        let b = &src[at..];
        b[..b.find("\n    }\n").unwrap()].to_string()
    };
    assert!(body("hand_back").contains(".compose_returned("));
    assert!(body("hand_back").contains("offer_starts("));
    assert!(body("hand_back").contains("offer_ends("));
    assert!(body("give_back_to").contains("self.as_mut().hand_back(&back.chat"));
    // A message with pictures no box took goes on to its kept draft.
    let rich = body("rich_failed");
    assert!(rich.contains("let (taken, _) = self.as_mut().hand_back(&back.chat, &back.draft);"));
    assert!(rich.contains("if taken {\n                return;"));
    assert!(rich.contains("returned_draft(back.draft, old)"));
}
