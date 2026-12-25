// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! What the fun picker and the compose box send as Teams sends it (pasted
//! pictures, custom emoji, stickers), and the meeting chat settings'
//! sentences the other tests don't reach.

use super::*;

fn media(kind: &str) -> ComposeMedia {
    ComposeMedia {
        kind: kind.into(),
        id: "0-wus-d1-abc".into(),
        title: "Cat & \"dog\"".into(),
        url: "https://us-api.asm.skype.com/v1/objects/0-wus-d1-abc/views/imgo".into(),
        width: 640,
        height: 480,
        file_size: 12_345,
        ..Default::default()
    }
}

#[test]
fn a_pasted_picture_goes_in_its_own_paragraph_at_its_size() {
    let html = compose_media_html(&media("pasted"));
    assert!(html.starts_with("</p><p><img "), "{html}");
    assert!(html.ends_with("></p><p>"), "{html}");
    for part in [
        "src=\"https://us-api.asm.skype.com/v1/objects/0-wus-d1-abc/views/imgo\"",
        "data-inline-image=\"true\"",
        "data-file-size=\"12345\"",
        "width=\"640\" height=\"480\"",
        "id=\"0-wus-d1-abc\" itemid=\"0-wus-d1-abc\"",
        "itemtype=\"http://schema.skype.com/AMSImage\"",
    ] {
        assert!(html.contains(part), "{part} in {html}");
    }
}

#[test]
fn a_custom_emoji_sits_in_the_line_by_its_name() {
    let mut m = media("custom");
    m.id = "party;doc-1".into();
    let html = compose_media_html(&m);
    assert!(html.starts_with("<span contenteditable=\"false\"><img "));
    assert!(html.contains("alt=\"Cat &amp; &quot;dog&quot;\""), "{html}");
    assert!(html.contains("itemid=\"party;doc-1\""));
    assert!(html.contains("itemtype=\"http://schema.skype.com/CustomEmoji\""));
    assert!(html.contains("style=\"width:20px;height:20px;\""));
}

#[test]
fn a_sticker_is_its_own_block_at_teams_size() {
    let html = compose_media_html(&media("sticker"));
    assert!(html.starts_with("</p><p>&nbsp;</p>\n<img "), "{html}");
    assert!(html.contains("height=\"180\""));
    assert!(html.contains("width=\"180\""));
    assert!(html.contains("itemtype=\"http://schema.skype.com/Sticker\""));
    assert!(html.contains("alt=\"Cat &amp; &quot;dog&quot;\""), "{html}");
}

#[test]
fn something_the_picker_doesnt_make_sends_nothing() {
    assert_eq!(compose_media_html(&media("video")), "");
    assert_eq!(compose_media_html(&ComposeMedia::default()), "");
}

#[test]
fn the_organizations_meeting_chat_settings_have_their_sentences() {
    for (value, text) in [
        (
            "InMeetingRestrictOrganizer",
            "Chat has been turned on for the duration of the meeting due to org policy.",
        ),
        (
            "ChatEnabledAnonymousDisabled",
            "Due to org policy, external people might not have access to the meeting chat.",
        ),
        (
            "InMeetingAnonymousDisabledRestrictOrganizer",
            "Due to org policy, external people might not have access to the meeting chat, and chat has been turned on for the duration of the meeting.",
        ),
    ] {
        assert_eq!(meeting_policy_text(value), text, "{value}");
    }
}

/// The box's text in RichText's export (TASK-1020): inline code, a quote
/// and a code block as the formatting bar makes them, a mention and a
/// custom emoji, with `at` put in the middle of the first line.
fn formatted_box(at: &str) -> String {
    format!(
        "<p>run <code>cargo test</code> with <a href=\"mention:8:orgid:ann#p1\">Ann</a>&nbsp;<img src=\"https://e/custom/party.png\" width=\"20\" height=\"20\">{at} now</p>\
         <blockquote><p>quoted line</p></blockquote>\
         <p itemtype=\"http://schema.skype.com/CodeBlockEditor\" id=\"codeBlockEditor-1\">&nbsp;</p><pre class=\"language-rust\" itemid=\"codeBlockEditor-1\"><code>fn main() {{\n    let x = 1;\n}}</code></pre>"
    )
}

fn party() -> ComposeMedia {
    let mut m = media("custom");
    m.id = "party;doc-1".into();
    m.title = "party".into();
    m.src = "https://e/custom/party.png".into();
    m.url = "https://e/custom/party/views/imgt2_anim".into();
    m
}

/// TASK-1020: with a picture, the text goes out formatted exactly as
/// without one (inline code, quote, code block with its lines and
/// language, the mention, the custom emoji), and the picture goes where it
/// was in the text, at its own size. Before, the picture path sent Qt's
/// own HTML: inline code as a white span, the quote and the code block as
/// plain lines.
#[test]
fn formats_go_out_the_same_with_a_picture_as_without() {
    let (without, mentions) = teams_html_with_media(&formatted_box(""), &[party()]);
    for part in [
        "<code>cargo test</code>",
        "<blockquote><p>quoted line</p></blockquote>",
        "<p itemtype=\"http://schema.skype.com/CodeBlockEditor\" id=\"codeBlockEditor-1\">",
        "<pre class=\"language-rust\" itemid=\"codeBlockEditor-1\"><code>fn main() {\n    let x = 1;\n}</code></pre>",
        "itemtype=\"http://schema.skype.com/Mention\"",
        "itemtype=\"http://schema.skype.com/CustomEmoji\"",
    ] {
        assert!(without.contains(part), "{part} in {without}");
    }
    assert!(!without.contains("background-color"), "{without}");
    assert_eq!(mentions.len(), 1);
    for kind in ["pasted", "image", "gif", "sticker"] {
        let mut pic = media(kind);
        pic.src = "file:///tmp/ost1020-pic.png".into();
        let at = "<img src=\"file:///tmp/ost1020-pic.png\" width=\"64\" height=\"48\">";
        let (with, with_mentions) =
            teams_html_with_media(&formatted_box(at), &[party(), pic.clone()]);
        let shown = compose_media_html(&pic);
        assert!(with.contains(&shown), "{kind}: {with}");
        // The same message once the picture is taken out…
        assert_eq!(with.replacen(&shown, "", 1), without, "{kind}");
        assert_eq!(with_mentions, mentions, "{kind}");
        // …the picture after the custom emoji and before " now", ahead of
        // the quote and the code block.
        let p = with.find(&shown).unwrap();
        assert!(with.find("CustomEmoji").unwrap() < p, "{kind}: {with}");
        assert!(p < with.find(" now").unwrap(), "{kind}: {with}");
        assert!(p < with.find("<blockquote>").unwrap(), "{kind}: {with}");
    }
    // A pasted picture keeps its size (the box's record of it).
    let mut pic = media("pasted");
    pic.src = "file:///tmp/ost1020-pic.png".into();
    pic.width = 64;
    pic.height = 48;
    let at = "<img src=\"file:///tmp/ost1020-pic.png\" width=\"64\" height=\"48\">";
    let (with, _) = teams_html_with_media(&formatted_box(at), &[party(), pic]);
    assert!(with.contains("width=\"64\" height=\"48\""), "{with}");
}

/// A pasted picture as the box holds it (not uploaded yet).
fn pasted_at(src: &str) -> ComposeMedia {
    ComposeMedia {
        kind: "pasted".into(),
        src: src.into(),
        path: src.into(),
        title: "image".into(),
        width: 64,
        height: 48,
        ..Default::default()
    }
}

/// A picture the box's HTML shows that wouldn't go: an `<img>` no item
/// names (teams_html_with_media leaves it out), or its place left as text.
#[test]
fn a_picture_that_wouldnt_go_is_counted_lost() {
    let p = "file:///home/u/.cache/ost/accounts/a/pasted/p1.png";
    let html =
        format!("<p><strong>hi</strong> bold<img src=\"{p}\" width=\"64\" height=\"48\"></p>");
    // Named: it goes.
    assert_eq!(lost_pictures(&html, &[pasted_at(p)]), 0);
    let (sent, _) = teams_html_with_media(&html, &[pasted_at(p)]);
    assert!(sent.contains("<img "), "{sent}");
    // Named by no item: it would go without it.
    assert_eq!(lost_pictures(&html, &[]), 1);
    assert_eq!(
        lost_pictures(&html, &[pasted_at("file:///elsewhere.png")]),
        1
    );
    let (sent, _) = teams_html_with_media(&html, &[]);
    assert!(!sent.contains("<img"), "{sent}");
    // Two pictures, one named.
    let two = format!("{html}<p><IMG width=\"1\" src=\"file:///b.png\"></p>");
    assert_eq!(lost_pictures(&two, &[pasted_at(p)]), 1);
    // A picture's place left as text is the box's to judge (only it knows
    // its pictures no longer in use): not counted here.
    assert_eq!(lost_pictures("<p>hi \u{fffc}</p>", &[]), 0);
    // No picture: nothing lost.
    assert_eq!(lost_pictures("<p><b>hi</b> &lt;img src=x&gt;</p>", &[]), 0);
    assert_eq!(lost_pictures("", &[]), 0);
}

/// An address with `&` is escaped in the box's HTML (`&amp;`) and raw in
/// its item: still the same picture, counted and sent (a GIF placed with
/// its web address, a file whose path has `&`).
#[test]
fn a_picture_whose_address_has_an_ampersand_is_named_and_sent() {
    let raw = "https://media.giphy.com/media/abc/200.gif?cid=1&rid=200.gif&ct=g";
    let gif = ComposeMedia {
        kind: "gif".into(),
        src: raw.into(),
        url: raw.into(),
        width: 200,
        height: 100,
        title: "cat".into(),
        ..Default::default()
    };
    let html = "<p>see <img src=\"https://media.giphy.com/media/abc/200.gif?cid=1&amp;rid=200.gif&amp;ct=g\" width=\"200\" height=\"100\"></p>";
    assert_eq!(lost_pictures(html, std::slice::from_ref(&gif)), 0);
    let (sent, _) = teams_html_with_media(html, std::slice::from_ref(&gif));
    assert!(
        sent.contains(
            "<img src=\"https://media.giphy.com/media/abc/200.gif?cid=1&amp;rid=200.gif&amp;ct=g\""
        ),
        "{sent}"
    );
    let file = pasted_at("file:///tmp/a&b.png");
    let html = "<p><img src=\"file:///tmp/a&amp;b.png\" width=\"64\" height=\"48\"></p>";
    assert_eq!(lost_pictures(html, std::slice::from_ref(&file)), 0);
    assert!(teams_html_with_media(html, &[file]).0.contains("<img "));
    // Written as a browser writes the attribute: an address already
    // escaped isn't escaped twice, and a `"` can't end it.
    let escaped = ComposeMedia {
        url: "https://media.giphy.com/media/abc/200.gif?cid=1&amp;ct=g".into(),
        ..gif.clone()
    };
    let one = compose_media_html(&escaped);
    assert!(
        one.contains("src=\"https://media.giphy.com/media/abc/200.gif?cid=1&amp;ct=g\""),
        "{one}"
    );
    assert!(!one.contains("&amp;amp;"), "{one}");
    let quoted = ComposeMedia {
        url: "https://media.giphy.com/a.gif?q=\"x\"&y=<1>".into(),
        title: "Tom & \"Jerry\"".into(),
        ..gif.clone()
    };
    let q = compose_media_html(&quoted);
    assert!(
        q.contains("src=\"https://media.giphy.com/a.gif?q=&quot;x&quot;&amp;y=&lt;1&gt;\""),
        "{q}"
    );
    assert!(
        q.contains("alt=\"Tom &amp; &quot;Jerry&quot; (GIF Image)\""),
        "{q}"
    );
    // (Decoded once: an escaped entity stays one.)
    assert_eq!(attr_unescaped("a&amp;lt;b&quot;&#39;&x"), "a&lt;b\"'&x");
}

/// A shared contact's card icon is OST's own (sent as the contact's
/// mention), never a lost picture: by its exact file only.
#[test]
fn a_shared_contacts_icon_is_not_a_lost_picture() {
    for src in [
        "qrc:/qt/qml/com/ost/desktop/assets/icons/contact-card-inline-light.svg",
        "qrc:/qt/qml/com/ost/desktop/assets/icons/contact-card-inline-dark.svg",
        "file:///opt/ost/assets/icons/contact-card-inline-dark.svg",
        CONTACT_CARD_SRC,
    ] {
        let html = format!(
            "<p><img src=\"{src}\" width=\"20\" height=\"20\"><a href=\"mention-contact:8:orgid:1\">Ada</a>&nbsp;</p>"
        );
        assert_eq!(lost_pictures(&html, &[]), 0, "{src}");
    }
    for src in [
        "file:///tmp/contact-card-inline-dark.svg",
        "https://e.com/assets/icons/contact-card-inline-dark.svg",
        "qrc:/qt/qml/com/ost/desktop/assets/icons/other.svg",
    ] {
        let html = format!("<p><img src=\"{src}\" width=\"20\" height=\"20\"></p>");
        assert_eq!(lost_pictures(&html, &[]), 1, "{src}");
    }
}

/// Everything a compose box can insert, as RichText's real export writes it
/// (desktop/src/glue_test.qml's run of 2026-12-24, on the MacBook), with
/// the item each insert keeps: none of it is a lost picture but a picture
/// pasted with its data in its address, which no item names (it went
/// without it, unsaid, until 0.6.5).
#[test]
fn what_the_box_inserts_is_never_a_lost_picture_through_the_real_export() {
    let item = |kind: &str, src: &str| ComposeMedia {
        kind: kind.into(),
        src: src.into(),
        path: if matches!(kind, "pasted" | "image") {
            src.into()
        } else {
            String::new()
        },
        url: if matches!(kind, "pasted" | "image") {
            String::new()
        } else {
            src.into()
        },
        width: 20,
        height: 20,
        ..Default::default()
    };
    let rows: [(&str, &str, Vec<ComposeMedia>, usize); 10] = [
        (
            "emoji",
            r#"<p><b>OST DIAG</b> bold <img src="https://statics.teams.cdn.office.net/evergreen-assets/personal-expressions/v2/assets/emoticons/smile/default/20_f.png" width="20" height="20"></p>"#,
            vec![item(
                "emoji",
                "https://statics.teams.cdn.office.net/evergreen-assets/personal-expressions/v2/assets/emoticons/smile/default/20_f.png",
            )],
            0,
        ),
        (
            "custom emoji",
            r#"<p><b>OST DIAG</b> bold <img src="file:///tmp/ostglue/custom.png" width="20" height="20"></p>"#,
            vec![item("custom", "file:///tmp/ostglue/custom.png")],
            0,
        ),
        (
            "GIF, its local copy",
            r#"<p><b>OST DIAG</b> bold <img src="file:///tmp/ostglue/gif.gif" width="200" height="100"></p>"#,
            vec![item("gif", "file:///tmp/ostglue/gif.gif")],
            0,
        ),
        (
            "GIF, its web address",
            r#"<p><b>OST DIAG</b> bold <img src="https://media.giphy.com/media/abc/200.gif?cid=1&amp;rid=200.gif&amp;ct=g" width="200" height="100"></p>"#,
            vec![item(
                "gif",
                "https://media.giphy.com/media/abc/200.gif?cid=1&rid=200.gif&ct=g",
            )],
            0,
        ),
        (
            "sticker",
            r#"<p><b>OST DIAG</b> bold <img src="https://example.com/st.png?a=1&amp;b=2" width="180" height="180"></p>"#,
            vec![item("sticker", "https://example.com/st.png?a=1&b=2")],
            0,
        ),
        (
            "captioned sticker",
            r#"<p><b>OST DIAG</b> bold <img src="file:///tmp/ostglue/cap.png" width="180" height="135"></p>"#,
            vec![item("image", "file:///tmp/ostglue/cap.png")],
            0,
        ),
        (
            "pasted picture, & in its path",
            r#"<p><b>OST DIAG</b> bold <img src="file:///tmp/ostglue/a&amp;b.png" width="64" height="48"></p>"#,
            vec![item("pasted", "file:///tmp/ostglue/a&b.png")],
            0,
        ),
        (
            "shared contact",
            r#"<p><b>OST DIAG</b> bold <img src="qrc:/qt/qml/com/ost/desktop/assets/icons/contact-card-inline-light.svg" width="20" height="20"><a href="mention-contact:8:orgid:1">Ada</a>&nbsp;</p>"#,
            vec![],
            0,
        ),
        (
            "mention",
            r#"<p><b>OST DIAG</b> bold <a href="mention:8:orgid:2">Bob</a>&nbsp;</p>"#,
            vec![],
            0,
        ),
        (
            "picture pasted with its data",
            r#"<p><b>OST DIAG</b> bold <img src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==" width="1" height="1"></p>"#,
            vec![],
            1,
        ),
    ];
    for (what, export, media, lost) in rows {
        assert_eq!(lost_pictures(export, &media), lost, "{what}");
        // (Each named picture goes in the message.)
        let (sent, _) = teams_html_with_media(export, &media);
        assert!(
            sent.matches("<img").count() >= media.len(),
            "{what}: {sent}"
        );
    }
}

/// The backend reads a box's pictures as one list: an item it can't read
/// (a null name, a size that isn't a whole number) empties the whole list,
/// unsaid. The picture still in the HTML is then named by none, so it is a
/// lost picture and the message is refused, never sent without it.
#[test]
fn a_picture_list_the_backend_cant_read_refuses_its_message() {
    let html =
        r#"<p>hi <img src="https://example.com/st.png?a=1&amp;b=2" width="180" height="180"></p>"#;
    for json in [
        r#"[{"src":"https://example.com/st.png?a=1&b=2","kind":"sticker","title":null}]"#,
        r#"[{"src":"https://example.com/st.png?a=1&b=2","kind":"sticker","width":180.5}]"#,
    ] {
        let media: Vec<ComposeMedia> = serde_json::from_str(json).unwrap_or_default();
        assert!(media.is_empty(), "{json}");
        assert_eq!(lost_pictures(html, &media), 1, "{json}");
    }
    // (Read, it goes.)
    let media: Vec<ComposeMedia> = serde_json::from_str(
        r#"[{"src":"https://example.com/st.png?a=1&b=2","kind":"sticker","title":"Hi"}]"#,
    )
    .unwrap();
    assert_eq!(lost_pictures(html, &media), 0);
}
