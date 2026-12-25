// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

#![cfg_attr(ost_coverage, coverage(off))]

use super::*;

const ME: &str = "8:orgid:11111111-2222-3333-4444-555555555555";
const PEER: &str = "8:orgid:aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
const BOT: &str = "28:aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
const CHAT: &str =
    "19:11111111-2222-3333-4444-555555555555_aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee@unq.gbl.spaces";

fn msg(mri: &str, name: &str) -> MessageView {
    MessageView {
        sender_mri: mri.into(),
        sender: name.into(),
        kind: "message".into(),
        ..Default::default()
    }
}

#[test]
fn direct_chat_learns_the_verified_peer_even_if_you_spoke_last() {
    let mut deleted = msg(PEER, "Deleted");
    deleted.deleted = true;
    let timeline = [
        msg(PEER, "Other Person"),
        deleted,
        msg("8:orgid:unrelated", "Not a participant"),
        msg(BOT, "Not a person"),
        msg(ME, "Your Name"),
    ];
    let name = from_timeline(CHAT, ME, false, &timeline);
    assert_eq!(name.as_deref(), Some("Other Person"));
    assert_eq!(from_timeline(CHAT, ME, false, &timeline[1..]), None);
    assert_eq!(from_timeline(CHAT, PEER, false, &timeline[..1]), None);
    assert_eq!(
        from_timeline("19:group@thread.v2", ME, false, &timeline),
        None
    );
}

#[test]
fn cached_and_fresh_bot_titles_require_the_bots_full_mri() {
    let timeline = [
        msg(BOT, "Help Desk"),
        msg(PEER, "Same GUID, wrong identity"),
        msg("28:bbbbbbbb-bbbb-cccc-dddd-eeeeeeeeeeee", "Another bot"),
        msg(ME, "Your Name"),
    ];
    let mut cached = api::ChatInfo {
        id: CHAT.into(),
        bot: true,
        name: "Unknown".into(),
        name_unresolved: true,
        ..Default::default()
    };
    let mut fresh = [json!({
        "id": CHAT, "isGroup": false, "bot": true, "name": "Unknown", "nameUnresolved": true
    })];
    fill_cached_title(&mut cached, ME, &timeline[1..]);
    assert!(cached.name_unresolved);
    assert_eq!(cached.name, "Unknown");
    assert_eq!(fill_unresolved(&mut fresh, CHAT, ME, &timeline[1..]), None);
    assert_eq!(fresh[0]["nameUnresolved"], true);

    fill_cached_title(&mut cached, ME, &timeline);
    assert_eq!(cached.name, "Help Desk");
    assert!(!cached.name_unresolved);
    let title = fill_unresolved(&mut fresh, CHAT, ME, &timeline);
    assert_eq!(title.as_deref(), Some("Help Desk"));
    assert_eq!(fresh[0]["name"], "Help Desk");
    assert_eq!(fresh[0]["nameUnresolved"], false);
}

#[test]
fn a_recovered_name_only_replaces_an_unresolved_direct_chat_title() {
    let mut rows = [json!({
        "id": CHAT, "isGroup": false, "name": "Placeholder", "nameUnresolved": true
    })];
    let timeline = [msg(PEER, "Other Person")];
    let title = fill_unresolved(&mut rows, CHAT, ME, &timeline);
    assert_eq!(title.as_deref(), Some("Other Person"));
    assert_eq!(rows[0]["nameUnresolved"], false);
    let later = [msg(PEER, "Do not overwrite")];
    assert_eq!(fill_unresolved(&mut rows, CHAT, ME, &later), None);
    assert_eq!(rows[0]["name"], "Other Person");
    rows[0]["name"] = json!("Unknown");
    assert_eq!(fill_unresolved(&mut rows, CHAT, ME, &later), None);
}
