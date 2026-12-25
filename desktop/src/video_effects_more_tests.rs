// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Video effects' small parts: the entry QML gets, Teams' messages for a
//! picture turned down, removing only real uploads, and the preview's
//! colour picker.

use super::*;

#[test]
fn an_entry_shows_its_thumbnail_not_its_source() {
    let e = Entry {
        id: "Microsoft_1".into(),
        name: "Office".into(),
        animated: true,
        src: "https://cdn/x.mp4".into(),
        thumb: "https://cdn/x.jpg".into(),
    };
    assert_eq!(
        e.json(),
        serde_json::json!({"id": "Microsoft_1", "name": "Office", "animated": true, "thumb": "https://cdn/x.jpg"})
    );
}

#[test]
fn turned_down_pictures_say_why() {
    assert_eq!(
        AddError::InvalidType.message(),
        "Couldn't add background: Invalid image type."
    );
    assert_eq!(
        AddError::InvalidSize.message(),
        "Couldn't add background: Invalid image size."
    );
    assert_eq!(AddError::Failed.message(), "Couldn't add background.");
}

/// Only a background id (a uuid) is removed, never a path; an id with no
/// file removes nothing.
#[test]
fn only_uploads_are_removed() {
    assert!(!remove_upload("../../.config/ost/desktop.json"));
    assert!(!remove_upload(""));
    assert!(!remove_upload("0b7c8f5e-0000-4000-8000-00000000dead"));
    assert!(uploads_dir().ends_with("ost/backgrounds/uploads"));
    // The catalog as loaded (none here): entries with ids only.
    assert!(catalog().iter().all(|e| !e.id.is_empty()));
}

/// The colour under a point of the preview (0–1 across), clamped to the
/// picture; none without a picture.
#[test]
fn the_preview_colour_is_read_at_a_point() {
    // 2 × 2: red, green / blue, white.
    let rgba = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 255, 255],
    ]
    .concat();
    teams_cli::calling::frames::publish("self", 2, 2, rgba);
    assert_eq!(preview_colour_at(0.0, 0.0), Some([255, 0, 0]));
    assert_eq!(preview_colour_at(1.0, 0.0), Some([0, 255, 0]));
    assert_eq!(preview_colour_at(0.0, 1.0), Some([0, 0, 255]));
    assert_eq!(preview_colour_at(0.9, 0.8), Some([255, 255, 255]));
    assert_eq!(preview_colour_at(-5.0, 7.0), Some([0, 0, 255]));
}

/// Codex on #970: Style my room's licence check read the licence once per
/// sign-in, so a Teams Premium trial started meanwhile showed Decorate
/// only after a restart. Against the fake services: the licence says no,
/// the licence is refreshed (as the trial's start does), and the next look
/// reads it again and offers Decorate. A read from before the refresh,
/// answering late, doesn't take it away again.
#[tokio::test]
async fn decorate_appears_once_the_licence_is_refreshed() {
    use teams_cli::test_support::{MockServer, signed_in_config};
    let server = MockServer::start();
    let mut cfg = signed_in_config();
    cfg.set_license_details(serde_json::json!({ "isTPManagement": false }));
    server.sign_in_with(cfg);
    let seat = Mutex::new(Seat {
        on: false,
        asked: false,
        ask: 0,
    });
    let offered = |seat: &Mutex<Seat>| style_my_room_rule(true, true, true, seat_of(seat).on);

    let first = seat_ask_due(&seat).unwrap();
    assert!(seat_answer(&seat, first, read_tp_management().await));
    assert!(!offered(&seat));
    assert_eq!(seat_ask_due(&seat), None, "read once, not at every look");

    // The trial's start: the licence fetched again, now with the seat.
    server.mint_tokens();
    server.json(
        "POST",
        "https://teams.microsoft.com/api/authsvc/v1.0/authz",
        200,
        serde_json::json!({"tokens": {"skypeToken": "new-skype", "expiresIn": 86399},
               "licenseDetails": {"isTPManagement": true}}),
    );
    let l = teams_cli::api::ecs::refresh_license().await.unwrap();
    assert_eq!(l["isTPManagement"], true);
    seat_reread(&seat, false);
    assert!(!offered(&seat), "until it's read again");

    let second = seat_ask_due(&seat).expect("asked again after the refresh");
    assert!(seat_answer(&seat, second, read_tp_management().await));
    assert!(offered(&seat), "Decorate without a restart");

    // The first read answering only now is from before the refresh.
    assert!(!seat_answer(&seat, first, Some(false)));
    assert!(offered(&seat));
    // A sign-in forgets the answer.
    seat_reread(&seat, true);
    assert!(!offered(&seat));
}
