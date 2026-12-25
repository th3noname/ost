// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Meeting chat setting sentences and the compose box's pasted pictures,
//! custom emoji and stickers.

use super::*;

#[test]
fn every_meeting_chat_setting_has_its_sentence() {
    let restrict = meeting_policy_text("InMeetingRestrictOrganizer");
    assert!(restrict.contains("org policy"), "{restrict}");
    assert!(restrict.contains("turned on"));
    let anon = meeting_policy_text("ChatEnabledAnonymousDisabled");
    assert!(anon.contains("external people"), "{anon}");
    let both = meeting_policy_text("InMeetingAnonymousDisabledRestrictOrganizer");
    assert!(
        both.contains("external people") && both.contains("duration"),
        "{both}"
    );
    assert_ne!(both, anon);
    assert_eq!(
        meeting_policy_text("SomethingNew"),
        meeting_policy_text("InMeeting"),
        "Teams' default"
    );
}

fn media(kind: &str) -> ComposeMedia {
    ComposeMedia {
        src: "local".into(),
        kind: kind.into(),
        id: "id&1".into(),
        title: "A <b>title</b>".into(),
        unicode: String::new(),
        url: "https://ams.test/x?a=1&b=2".into(),
        width: 640,
        height: 480,
        path: String::new(),
        file_size: 12345,
    }
}

#[test]
fn pasted_pictures_custom_emoji_and_stickers_go_as_teams_sends_them() {
    let p = compose_media_html(&media("pasted"));
    assert!(p.contains("data-inline-image=\"true\""), "{p}");
    assert!(p.contains("data-file-size=\"12345\""));
    assert!(p.contains("width=\"640\" height=\"480\""), "its own size");
    assert!(p.contains("id=\"id&amp;1\""), "{p}");
    assert!(
        p.contains("target-src=\"https://ams.test/x?a=1&amp;b=2\""),
        "{p}"
    );
    let c = compose_media_html(&media("custom"));
    assert!(c.contains("http://schema.skype.com/CustomEmoji"), "{c}");
    assert!(c.contains("alt=\"A &lt;b&gt;title&lt;/b&gt;\""), "{c}");
    let s = compose_media_html(&media("sticker"));
    assert!(s.contains("http://schema.skype.com/Sticker"), "{s}");
    assert!(s.contains("height=\"180\"") && s.contains("width=\"180\""));
    assert_eq!(compose_media_html(&media("hologram")), "");
}

/// Editing a message keeps its stickers and custom emoji, turns an
/// unfurled Loop link back into its link, and drops pictures it can't show.
#[test]
fn the_edit_box_keeps_stickers_custom_emoji_and_loop_links() {
    let marked = "<p>a <img src=\"ost-pic:0\"> b <img src=\"ost-pic:1\"> c <img src=\"ost-pic:2\"> \
        <img src=\"ost-pic:9\"> <img src=\"ost-custom-emoji:doc1\" alt=\"party\"> \
        <img src=\"ost-contact-card\"></p>";
    let pics = vec![
        "a href=\"https://loop.example/p/1\" class=\"loop\"".to_string(),
        "img src=\"https://teams.public.onecdn.static.microsoft/s/cat.png\" itemtype=\"http://schema.skype.com/Sticker\" alt=\"Cat\" width=\"300\" height=\"300\"".to_string(),
        "img src=\"https://ams.example/x\" itemid=\"bad id!\" width=\"100\" height=\"100\"".to_string(),
    ];
    let (html, media) = edit_form(marked, &pics, &[]);
    assert!(
        html.contains("<a href=\"https://loop.example/p/1\">https://loop.example/p/1</a>"),
        "{html}"
    );
    assert!(html.contains("ost-contact-card"), "{html}");
    assert!(!html.contains("ost-pic:"), "{html}");
    let sticker = media
        .iter()
        .find(|m| m.kind == "sticker")
        .expect("the sticker");
    assert_eq!(
        sticker.url,
        "https://teams.public.onecdn.static.microsoft/s/cat.png"
    );
    assert_eq!(sticker.title, "Cat");
    assert!(html.contains("width=\"180\" height=\"180\""), "{html}");
    let custom = media
        .iter()
        .find(|m| m.kind == "custom")
        .expect("the custom emoji");
    assert_eq!(custom.id, "party;doc1");
    assert_eq!(custom.title, "party");
    assert!(
        media.iter().all(|m| m.kind != "image"),
        "no picture without its id"
    );
}
