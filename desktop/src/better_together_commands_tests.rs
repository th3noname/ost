// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Better Together's commands from phones this PC doesn't know: refused
//! without changing the list; a response reaches whoever waits for it.

use super::*;
use teams_cli::api::better_together::TransportDetails;

fn msg(command: &str, details: serde_json::Value) -> Message {
    Message {
        registration_id: "phone-unknown".into(),
        command: command.into(),
        command_details: details.to_string(),
        transport_details: TransportDetails {
            url: "https://bt.example/unknown".into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[tokio::test]
async fn an_unknown_phones_commands_change_nothing() {
    let before = devices_json();
    for (c, d) in [
        (command::UNPAIR, serde_json::json!({})),
        (command::LOCKED, serde_json::json!({})),
        (command::UNLOCKED, serde_json::json!({})),
        // Moving another phone's pairing: not the phone itself.
        (
            command::UPDATE_ENDPOINT,
            serde_json::json!({"previousEndpointId": "phone-a", "newEndpointId": "phone-b"}),
        ),
        ("dance", serde_json::json!({})),
    ] {
        on_command(&Desktop, msg(c, d)).await;
    }
    assert_eq!(devices_json(), before);
    // Where an unpaired sender's commands come from isn't kept.
    assert!(!state().urls.contains_key("phone-unknown"));

    // A response goes to the command waiting for it.
    let (tx, rx) = tokio::sync::oneshot::channel();
    state().waiting.insert("cause-bt-1".into(), tx);
    on_command(
        &Desktop,
        msg(
            command::RESPONSE,
            serde_json::json!({"requestCauseId": "cause-bt-1", "statusCode": 200}),
        ),
    )
    .await;
    assert_eq!(rx.await.unwrap()["statusCode"], 200);
    // No one waits: nothing happens.
    on_command(
        &Desktop,
        msg(
            command::RESPONSE,
            serde_json::json!({"requestCauseId": "nobody"}),
        ),
    )
    .await;

    // Without this PC's push channel, nothing can be sent; an unknown
    // phone's Disconnect does nothing.
    assert_eq!(
        send(
            &Desktop,
            "phone-unknown",
            command::KEEP_ALIVE,
            serde_json::json!({}),
            None
        )
        .await,
        Err("not connected".to_string())
    );
    unpair("phone-unknown".into());
    answer(true);
    assert_eq!(devices_json(), before);
}
