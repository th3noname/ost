// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The POST body for what the other tests don't send: pictures with their
//! blur hashes, a Loop component, an app's message back, and a legacy
//! channel's posts and replies.

use super::*;

fn chat_message() -> Outgoing {
    Outgoing {
        conversation_id: "19:a_b@unq.gbl.spaces".into(),
        client_message_id: "123".into(),
        content: "<p>hi</p>".into(),
        display_name: "Me".into(),
        sender_mri: "8:orgid:x".into(),
        compose_time: "2026-01-01T00:00:00.000Z".into(),
        arrival_ms: 1_767_225_600_000,
        created_ms: 0,
        state: SendState::Sending,
        pipeline_status: None,
        failures: 0,
        queued: false,
        server_id: None,
        quote: None,
        importance: String::new(),
        mentions: String::new(),
        subject: String::new(),
        title: String::new(),
        banner_theme: None,
        banner_image: None,
        shared_in_main: false,
        threads_layout: false,
        ams_references: Vec::new(),
        blur_hash: Vec::new(),
        url_preview: None,
        url_preview_on_send: true,
        app_card: None,
        bot_message_back: false,
        loop_component: None,
        reply_permission: String::new(),
        cross_post_channels: Vec::new(),
        in_channel: false,
        local_files: Vec::new(),
    }
}

#[test]
fn pictures_carry_their_blur_hashes() {
    let mut o = chat_message();
    o.blur_hash = vec![("LEHV6nWB2y".into(), "0-wus-d1-abc".into())];
    let b = post_body(&o);
    let list: serde_json::Value =
        serde_json::from_str(b["properties"]["blurHash"].as_str().unwrap()).unwrap();
    assert_eq!(
        list,
        serde_json::json!([{ "blurhash": "LEHV6nWB2y", "imageId": "0-wus-d1-abc" }])
    );
}

#[test]
fn a_loop_component_is_embedded_after_the_text() {
    let mut o = chat_message();
    o.loop_component = Some(LoopEmbed {
        component_url: "https://contoso.sharepoint.com/:fl:/g/x".into(),
        card_client_id: "card-1".into(),
    });
    let b = post_body(&o);
    assert_eq!(
        b["content"],
        format!("<p>hi</p>{}", loop_embed_span("card-1"))
    );
    let cards: serde_json::Value =
        serde_json::from_str(b["properties"]["cards"].as_str().unwrap()).unwrap();
    assert_eq!(cards[0]["cardClientId"], "card-1");
    assert_eq!(
        cards[0]["content"]["componentUrl"],
        "https://contoso.sharepoint.com/:fl:/g/x"
    );
}

#[test]
fn an_apps_message_back_is_plain_text_kept_from_bots() {
    let mut o = chat_message();
    o.bot_message_back = true;
    let b = post_body(&o);
    assert_eq!(b["messagetype"], "Text");
    assert_eq!(b["properties"]["skipfanouttobots"], true);
}

#[test]
fn a_listed_legacy_channel_gets_the_channel_fields() {
    // A legacy team's channel id ends like a group chat's; only the
    // desktop's mark (from the teams list) makes it a channel.
    let mut o = chat_message();
    o.conversation_id = "19:legacy@thread.skype".into();
    o.subject = "OST test subheading".into();
    o.reply_permission = "AuthorAndOwners".into();
    let b = post_body(&o);
    assert!(b["properties"].get("subject").is_none(), "a group chat's");
    assert!(b.get("postType").is_none());

    o.in_channel = true;
    let b = post_body(&o);
    assert_eq!(b["properties"]["subject"], "OST test subheading");
    assert_eq!(b["properties"]["replyPermission"], "AuthorAndOwners");
    assert_eq!(b["postType"], "Standard");

    // Its replies name the channel and the thread, as a modern channel's.
    o.conversation_id = "19:legacy@thread.skype;messageid=1794312901896".into();
    let b = post_body(&o);
    assert_eq!(b["conversationid"], "19:legacy@thread.skype");
    assert_eq!(b["replyChainId"], "1794312901896");
    assert!(b.get("postType").is_none());
}
