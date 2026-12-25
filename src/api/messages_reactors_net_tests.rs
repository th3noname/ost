// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Who reacted, against the local test server when the service repeats
//! itself or the name lookups fail.

use super::*;
use crate::test_support::{MockServer, Reply};
use serde_json::json;

const CHAT: &str = "https://amer.ng.msg.teams.microsoft.com";
const MT: &str = "https://teams.microsoft.com/api/mt/amer";

fn mri() -> String {
    format!("8:orgid:{}", uuid::Uuid::new_v4())
}

/// A service that keeps saying there's more, under the same cursor, is
/// read once more and no further: the list opens with whom it gave.
#[tokio::test]
async fn who_reacted_stops_when_the_service_repeats_its_cursor() {
    let server = MockServer::start();
    let client = server.sign_in();
    let (a, b) = (mri(), mri());
    remember_name(&a, "Ann Reacts");
    remember_name(&b, "Bo Reacts");
    let url = format!(
        "{CHAT}/v1/threads/19%3Aloop%40thread.v2/messages/1800/annotations?filter=Type&value=like&pageSize=100"
    );
    let (a2, b2) = (a.clone(), b.clone());
    server.on("GET", &url, move |r| {
        // The same answer for every page: more, under cursor "c".
        let who = if r.header("cursor").is_some() {
            &b2
        } else {
            &a2
        };
        Reply::json(
            200,
            json!({"annotations": [{"mri": who}], "hasNext": true, "cursor": "c"}),
        )
    });
    let users = reaction_users(&client, "19:loop@thread.v2", "1800", "like", "8:orgid:me")
        .await
        .unwrap();
    let names: Vec<_> = users.people.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["Ann Reacts", "Bo Reacts"]);
    // (It said there was more: the list isn't everyone.)
    assert!(!users.complete);
    assert_eq!(server.requests_to(&url).len(), 2);
}

/// A later page that can't be had (throttled, or the connection drops)
/// keeps the people the earlier pages named, and says the list isn't
/// complete rather than show it as if fewer had reacted; only a first page
/// that fails fails the list.
#[tokio::test]
async fn a_later_page_that_fails_keeps_who_was_loaded_and_says_so() {
    let throttled = || Reply::status(429).header("retry-after", "30");
    for later in [throttled(), Reply::hang_up()] {
        let server = MockServer::start();
        let client = server.sign_in();
        let (a, b) = (mri(), mri());
        remember_name(&a, "Ann Early");
        remember_name(&b, "Bo Early");
        let url = format!(
            "{CHAT}/v1/threads/19%3Apaged%40thread.v2/messages/1802/annotations?filter=Type&value=like&pageSize=100"
        );
        server.sequence(
            "GET",
            &url,
            vec![
                Reply::json(
                    200,
                    json!({"annotations": [{"mri": a}, {"mri": b}], "hasNext": true, "cursor": "c2"}),
                ),
                later,
            ],
        );
        let users = reaction_users(&client, "19:paged@thread.v2", "1802", "like", "8:orgid:me")
            .await
            .unwrap();
        let names: Vec<_> = users.people.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(names, ["Ann Early", "Bo Early"]);
        assert!(!users.complete);
        let sent = server.requests_to(&url);
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[1].header("cursor"), Some("c2"));
    }
    for first in [throttled(), Reply::hang_up()] {
        let server = MockServer::start();
        let client = server.sign_in();
        let url = format!(
            "{CHAT}/v1/threads/19%3Afirst%40thread.v2/messages/1803/annotations?filter=Type&value=like&pageSize=100"
        );
        server.sequence("GET", &url, vec![first]);
        assert!(
            reaction_users(&client, "19:first@thread.v2", "1803", "like", "8:orgid:me")
                .await
                .is_err()
        );
    }
}

/// Reactors whose names aren't known are looked up; one the lookup can't
/// name (it fails, or doesn't know them) is listed as Teams lists them,
/// "Unknown user", in their place, never dropped.
#[tokio::test]
async fn reactors_the_lookup_cant_name_are_listed_as_unknown() {
    let server = MockServer::start();
    server.mint_tokens();
    let client = server.sign_in();
    let (known, unknown) = (mri(), mri());
    server.json(
        "POST",
        &format!("{MT}/beta/users/fetchShortProfile"),
        200,
        json!({"value": [{"mri": known, "displayName": "Kim Looked-Up"}]}),
    );
    server.json(
        "POST",
        "https://graph.microsoft.com/v1.0/$batch",
        503,
        json!({"error": {"code": "serviceUnavailable"}}),
    );
    let url = format!(
        "{CHAT}/v1/threads/19%3Anames%40thread.v2/messages/1801/annotations?filter=Type&value=heart&pageSize=100"
    );
    server.json(
        "GET",
        &url,
        200,
        json!({"annotations": [{"mri": unknown}, {"mri": known}], "hasNext": false}),
    );
    let users = reaction_users(&client, "19:names@thread.v2", "1801", "heart", &known)
        .await
        .unwrap();
    assert!(users.complete);
    let got: Vec<_> = users
        .people
        .iter()
        .map(|u| (u.mri.as_str(), u.name.as_str(), u.me))
        .collect();
    assert_eq!(
        got,
        [
            (unknown.as_str(), "Unknown user", false),
            (known.as_str(), "Kim Looked-Up", true),
        ]
    );
}
